"""Check the Apple provisioning profile before letting Xcode sign a device build.

The host first verifies the CMS envelope with macOS security. This code only inspects
its decoded plist. It never creates profiles, certificates or private keys.
"""

import datetime as dt
import hashlib
from pathlib import Path
import plistlib
import re
import sys
import uuid

BUNDLE = "io.github.deepshawn.infinity"


def options(profile: dict, identities: str, now: dt.datetime) -> tuple[str, str, str, dict]:
    if "iOS" not in profile["Platform"] or not profile["CreationDate"] <= now < profile["ExpirationDate"]:
        raise ValueError("需要在有效期内的 iOS 描述文件")
    profile_id = str(uuid.UUID(profile["UUID"])).upper()
    team, = profile["TeamIdentifier"]
    rights = profile["Entitlements"]
    if not re.fullmatch("[A-Z0-9]{10}", team) or team != rights["com.apple.developer.team-identifier"]:
        raise ValueError("描述文件中的团队标识不一致")
    valid = {prefix + "." + BUNDLE for prefix in profile["ApplicationIdentifierPrefix"]}
    if rights["application-identifier"] not in valid:
        raise ValueError("描述文件必须明确匹配本项目的应用标识")
    # Apple's security tool identifies a local signing identity by its certificate's SHA-1.
    available = {x.upper() for x in re.findall(r"^\s*\d+\)\s+([a-fA-F0-9]{40})\b", identities, re.M)}
    allowed = {hashlib.sha1(cert, usedforsecurity=False).hexdigest().upper() for cert in profile["DeveloperCertificates"]}
    both = sorted(available & allowed)
    if not both:
        raise ValueError("临时钥匙串里没有描述文件允许的有效签名身份")
    if rights.get("get-task-allow"):
        raise ValueError("正式导出需要分发证书和分发描述文件")
    if profile.get("ProvisionsAllDevices"):
        method = "enterprise"
    elif profile.get("ProvisionedDevices"):
        method = "release-testing"
    else:
        method = "app-store-connect"
    return team, profile_id, both[0], {
        "method": method, "destination": "export", "teamID": team,
        "signingStyle": "manual", "signingCertificate": both[0],
        "provisioningProfiles": {BUNDLE: profile_id}, "manageAppVersionAndBuildNumber": False,
    }


def main(folder: Path):
    profile = plistlib.loads((folder / "profile.plist").read_bytes())
    identities = (folder / "identities").read_text()
    team, profile_id, cert, config = options(profile, identities, dt.datetime.now(dt.timezone.utc).replace(tzinfo=None))
    (folder / "ExportOptions.plist").write_bytes(plistlib.dumps(config))
    (folder / "signing").write_text(f"{team} {profile_id} {cert} {config['method']}\n")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
