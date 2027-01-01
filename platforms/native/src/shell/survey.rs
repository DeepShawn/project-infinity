//! Read-only diagnostics for window tests. The driver touches OS coordinates.
//! It cannot set the screen, bypass a transition, or modify a saved game.
use super::{App, Plan};

#[derive(Default)]
pub(super) struct Survey {
    last: Option<Layout>,
    since: Option<f64>,
    travel: bool,
    optics: bool,
    acoustic: bool,
    undertow: bool,
    meridian: bool,
    balance: bool,
    narrows: bool,
    caustic: bool,
    guide: bool,
    rates: bool,
    wings: bool,
    dayfall: bool,
    streams: bool,
    room_guide: bool,
    lesson: bool,
    parallax: bool,
    fix: bool,
    freight: bool,
    returning: bool,
    armillary: bool,
    documents: bool,
    ferry: bool,
    loom: bool,
    imprint: bool,
    coast: bool,
    umbra: bool,
}

#[derive(PartialEq)]
struct Layout {
    view: &'static str,
    size: (u32, u32),
    control: &'static str,
    at: [u32; 2],
    flight: Option<String>,
}

impl Survey {
    pub(super) fn open(plan: &Plan) -> Option<Self> {
        let freight = plan.stop.is_some() && std::env::var_os("INFINITY_FREIGHT_TEST").is_some();
        let lesson = plan.stop.is_some() && std::env::var_os("INFINITY_LESSON_TEST").is_some();
        (plan.stop.is_some() || std::env::var_os("INFINITY_SURVEY").is_some() || std::env::var_os("INFINITY_SELFTEST").is_some() || std::env::args().any(|v| v == "--selftest"))
            .then(|| Self {
                documents: plan.stop.is_some() && std::env::var_os("INFINITY_DOCUMENT_TEST").is_some(),
                armillary: plan.stop.is_some() && std::env::var_os("INFINITY_ARMILLARY_TEST").is_some(),
                lesson,
                streams: plan.stop.is_some() && std::env::var_os("INFINITY_STREAM_TEST").is_some(),
                dayfall: plan.stop.is_some() && std::env::var_os("INFINITY_DAYFALL_TEST").is_some(),
                wings: plan.stop.is_some() && std::env::var_os("INFINITY_WINGS_TEST").is_some(),
                rates: plan.stop.is_some() && std::env::var_os("INFINITY_RATES_TEST").is_some(),
                freight,
                fix: freight || plan.stop.is_some() && std::env::var_os("INFINITY_FIX_TEST").is_some(),
                parallax: plan.stop.is_some() && std::env::var_os("INFINITY_PARALLAX_TEST").is_some(),
                guide: lesson || plan.stop.is_some() && (std::env::var_os("INFINITY_GUIDE_TEST").is_some()
                    || std::env::var_os("INFINITY_ROOM_GUIDE_TEST").is_some()),
                room_guide: lesson || plan.stop.is_some() && std::env::var_os("INFINITY_ROOM_GUIDE_TEST").is_some(),
                caustic: plan.stop.is_some() && std::env::var_os("INFINITY_CAUSTIC_TEST").is_some(),
                returning: plan.stop.is_some() && std::env::var_os("INFINITY_RETURNING_TEST").is_some(),
                narrows: plan.stop.is_some() && std::env::var_os("INFINITY_NARROWS_TEST").is_some(),
                balance: plan.stop.is_some() && std::env::var_os("INFINITY_BALANCE_TEST").is_some(),
                meridian: plan.stop.is_some() && std::env::var_os("INFINITY_MERIDIAN_TEST").is_some(),
                undertow: plan.stop.is_some() && std::env::var_os("INFINITY_UNDERTOW_TEST").is_some(),
                acoustic: plan.stop.is_some() && std::env::var_os("INFINITY_ACOUSTIC_TEST").is_some(),
                optics: plan.stop.is_some() && std::env::var_os("INFINITY_OPTICS_TEST").is_some(),
                travel: plan.stop.is_some() && std::env::var_os("INFINITY_TRAVEL_TEST").is_some(),
                coast: plan.stop.is_some() && std::env::var_os("INFINITY_COAST_TEST").is_some(),
                umbra: plan.stop.is_some() && std::env::var_os("INFINITY_UMBRA_TEST").is_some(),
                loom: plan.stop.is_some() && std::env::var_os("INFINITY_LOOM_TEST").is_some(),
                imprint: plan.stop.is_some() && std::env::var_os("INFINITY_IMPRINT_TEST").is_some(),
                ferry: plan.stop.is_some() && std::env::var_os("INFINITY_FERRY_TEST").is_some(),
                ..Self::default()
            })
    }
    pub(super) fn wake(&mut self, on: bool) {
        self.last = None;
        log::info!("PROBE {}", if on { "shown" } else { "hidden" });
    }
    pub(super) fn observe(&mut self, app: &App, size: (u32, u32), scale: f32) {
        #[cfg(target_os = "ios")]
        crate::simulator::submitted(app.r.presented());
        let view = app.screen();
        let control = match view {
            "home" if self.streams && app.spot("prism-flow").is_some() => "prism-flow",
            "home" if self.streams => "prism-find",
            "infall" if self.streams => "flow-reset",
            "home" if self.dayfall => "rooms",
            "atlas" if self.dayfall => "umbra",
            "umbra" if self.dayfall && app.spot("sun-east").is_some() => "sun-east",
            "umbra" if self.dayfall => "day-book",
            "explore" if self.dayfall => "sun-take",
            "home" if self.wings => "table",
            "sandbox" if self.wings && app.spot("butterfly").is_some() => "butterfly",
            "sandbox" if self.wings && app.spot("flutter-back").is_some() => "flutter-back",
            "sandbox" if self.wings => "back",
            "home" if self.rates => "set",
            "settings" if self.rates => "rates",
            "rates" if self.rates && app.spot("pace-erase").is_some() => "pace-erase",
            "rates" if self.rates => "pace-toggle",
            "home" if self.fix => "rooms",
            "atlas" if self.fix => "fix",
            "explore" if self.fix => "back",
            "seal" if self.freight => {
                if app.spot("hand-next").is_some() { "hand-next" } else { "hand-turn:4" }
            }
            "chamber" if self.freight => {
                if app.spot("next").is_some() { "next" } else { "seal-walk" }
            }
            "shadowpost" if self.fix => "duet-ask",
            "inkshadow" if self.fix => "shadow-wait",
            "inkwalk" if self.fix => {
                // The movement keys exist during a stride, but they cannot
                // be acted on until physical braking has finished.
                if app.spot("walk-return").is_some() { "walk-return" }
                else if app.spot("walk-help").is_some() { "walk-help" }
                else if app.spot("walk-go").is_some() { "walk-go" }
                else { return }
            }
            "windpost" if self.fix => {
                let Some(k)=["wind-send", "wind-invert", "wind-retry", "wind-reset", "ink-copy"].into_iter().find(|k|app.spot(k).is_some()) else {return};
                k
            }
            "fix" if self.fix => {
                if app.spot("call-wind").is_some() { "call-wind" }
                else if app.spot("call-mark").is_some() { "call-mark" }
                else if app.spot("call-pick:0").is_some() { "call-pick:0" }
                else if app.spot("call-land").is_some() { "call-land" }
                else { return }
            }
            "home" if self.parallax => "rooms",
            "atlas" if self.parallax => "parallax",
            "explore" if self.parallax => {
                let Some(control) = ["glass-explore", "glass-sail", "glass-minus", "glass-shoot", "glass-begin", "shelf-send", "shelf-original"]
                    .into_iter().find(|k| app.spot(k).is_some()) else { return };
                control
            }
            "relay" if self.lesson => "take",
            "home" if self.room_guide => "rooms",
            "atlas" if self.room_guide => "enter",
            "chamber" if self.room_guide && app.spot("m0").is_some() => "m0",
            "home" if self.guide => "wiki",
            "guide" if self.guide => "wiki-back",
            "twins" if self.guide && app.spot("twin-close").is_some() => "twin-close",
            "twins" if self.guide => "twin-back",
            "righting" if self.guide && app.spot("keel-close").is_some() => "keel-close",
            "righting" if self.guide => "keel-back",
            "armillary" if self.guide && app.spot("post-close").is_some() => "post-close",
            "armillary" if self.guide => "orbit-back",
            "home" if self.documents && app.spot("open-file").is_some() => "open-file",
            "home" if self.documents => "inbox",
            "axiom" if self.documents => "proof-back",
            "home" if self.armillary => "armillary",
            "armillary" if self.armillary && app.spot("post-close").is_some() => "post-close",
            "armillary" if self.armillary => "orbit-back",
            "home" if self.caustic => "braid",
            "braid" if self.caustic => "caustic",
            "caustic" if self.caustic && app.spot("lens-close").is_some() => "lens-close",
            "caustic" if self.caustic => "lens-back",
            "narrows" if self.caustic => "burn-back",
            "home" if self.returning => "rooms",
            "atlas" if self.returning => "returning",
            "returning" if self.returning && app.spot("rift-close").is_some() => "rift-close",
            "returning" if self.returning => "rift-back",
            "home" if self.narrows => "braid",
            "braid" if self.narrows => "narrows",
            "narrows" if self.narrows && app.spot("burn-close").is_some() => "burn-close",
            "narrows" if self.narrows => "burn-back",
            "home" if self.balance => "braid",
            "braid" if self.balance => "dark-star",
            "dark-star" if self.balance => "dark-back",
            "sandbox" if self.balance => "back",
            "home" if self.meridian => "braid",
            "braid" if self.meridian => "seventh",
            "ripple" if self.meridian => "wave-back",
            "sonar" if self.meridian => "ear-back",
            "meridian" if self.meridian && app.spot("plate-back").is_some() => "plate-back",
            "meridian" if self.meridian => "star-back",
            "home" if self.undertow => "braid",
            "braid" if self.undertow => "phase-sea",
            "ripple" if self.undertow => "reverse",
            "undertow" if self.undertow => "return-back",
            "home" if self.acoustic => "rooms",
            "atlas" if self.acoustic => "room:17",
            "sonar" if self.acoustic => "ear-back",
            "chamber" if self.acoustic && app.spot("knock-rows").is_some() => "knock-rows",
            "chamber" if self.acoustic && app.spot("ruler-knock").is_some() => "ruler-knock",
            "chamber" if self.acoustic => "ruler",
            "home" if self.optics => "table",
            "sandbox" if self.optics && app.spot("scene:4").is_some() => "scene:4",
            "sandbox" if self.optics => "lever",
            "bezel" if self.optics => "echo-probe",
            "home" if self.coast || self.umbra => "rooms",
            "atlas" if self.umbra => "umbra",
            "umbra" if self.umbra && app.spot("sky-shot").is_some() => "sky-shot",
            "umbra" if self.umbra => "sky-book",
            "atlas" if self.coast => "beacon",
            "beacon" if self.coast && app.spot("beacon-land").is_some() => "beacon-land",
            "beacon" if self.coast => "beacon-sail",
            "loom" if self.loom && app.spot("loom-file").is_some() => "loom-file",
            "loom" if self.loom => "loom-play",
            "imprint" if self.imprint && app.spot("cast-file").is_some() => "cast-file",
            "imprint" if self.imprint && app.spot("cast-forward").is_some() => "cast-forward",
            "imprint" if self.imprint => "cast-check",
            "chamber" if self.loom && app.spot("next").is_some() => "next",
            "chamber" if self.loom && app.spot("ruler-stamp").is_some() => "ruler-stamp",
            "chamber" if self.loom => "ruler",
            "harbor" if self.ferry && app.spot("ferry-next").is_some() => "ferry-world",
            "harbor" if self.ferry && app.spot("ferry-retry").is_some() => "ferry-retry",
            "harbor" if self.ferry => "ferry-launch",
            "postlight" if self.ferry && app.spot("post-visit").is_some() => "post-visit",
            "postlight" if self.ferry => "post-launch",
            "sandbox" if self.ferry && app.spot("export").is_some() => "export",
            "sandbox" if self.ferry && app.spot("tab:2").is_some() => "tab:2",
            "sandbox" if self.ferry => "menu",
            "reef" if self.travel && app.spot("reef-file").is_some() => "reef-file",
            "reef" if self.travel => "reef-send",
            "braid" if self.travel => "seam-back",
            "sling" if self.travel => "shot-back",
            "home" if self.travel && app.spot("journey").is_some() => "journey",
            "home" if self.travel => "table",
            "journey" if self.travel && app.spot("stamp-back").is_some() => "stamp-back",
            "journey" if self.travel && app.spot("carry").is_some() => "carry",
            "journey" if self.travel => "pack",
            "relay" if self.travel && app.spot("export-reel").is_some() => "export-reel",
            "relay" if self.travel && app.spot("relay-start").is_some() => "take",
            "relay" if self.travel => "relay-end",
            "chamber" if self.travel && app.spot("m0").is_some() => "m0",
            "sandbox" | "studio" if self.travel => "back",
            "guide" if app.spot("wiki-first").is_some() => "wiki-first",
            "guide" => "wiki-exit",
            "home" => "letter",
            "letter" if app.spot("add-layer").is_some() => "add-layer",
            "letter" => "send-star",
            "sandbox" => "collect",
            "studio" => "test",
            "chamber" => "pause",
            _ => "back",
        };
        let Some(rect) = app.spot(control) else { return };
        let Some(at) = center(rect, size, scale) else { return };
        // The ferry observation contains only the numeric dial, time,
        // navigation and validation fields. It runs in timed checks only.
        let flight = match view {
            "infall" if self.streams => Some(app.peek()),
            "umbra" if self.dayfall => Some(app.peek()),
            "explore" if self.dayfall => {
                let s=app.peek();
                if !s.contains("\"solid\":true"){return}
                // Only the clock and viewing mode have to settle. The
                // ground workers can still add tiles and moving animals.
                Some(s.split_once(",\"day\":").and_then(|(_,d)|d.split_once(",\"eye\":")).map(|p|p.0.to_string()).unwrap_or_default())
            }
            "sandbox" if self.wings && control!="butterfly" => {
                let report = app.peek();
                if report.contains("\"stop\":\"pending\"") { return }
                Some(report)
            }
            "rates" if self.rates => Some(app.peek()),
            "seal" if self.freight => {
                let status = app.peek();
                if status.contains("\"moving\":true") { return }
                Some(status)
            }
            "chamber" if self.freight => {
                let Some(status) = app.freight_measure() else { return };
                Some(status)
            }
            "fix" | "windpost" | "inkwalk" | "inkshadow" | "shadowpost" if self.fix => Some(app.peek()),
            "explore" if self.fix => {
                let status = app.peek();
                if !status.contains("\"local\":{") { return }
                Some(status)
            }
            "explore" if self.parallax => {
                let status=app.peek();
                if let Some((_,book))=status.split_once("\"library\":")
                    && !book.contains("\"ready\":true") {
                    return;
                }
                Some(status)
            },
            "relay" if self.lesson => Some(app.peek()),
            "chamber" if self.room_guide && control == "m0" => Some(app.peek()),
            "guide" | "armillary" | "twins" | "righting" if self.guide => Some(app.peek()),
            "chamber" if self.acoustic && control!="ruler" => app.acoustic_measure(),
            "sonar" if self.acoustic => Some(app.peek()),
            "axiom" if self.documents => app.handoff_measure(),
            "armillary" if self.armillary => Some(app.peek()),
            "caustic" | "narrows" if self.caustic => Some(app.peek()),
            "returning" if self.returning => Some(app.peek()),
            "narrows" if self.narrows => Some(app.peek()),
            "dark-star" if self.balance => Some(app.peek()),
            "sandbox" if self.balance => app.optics_measure(),
            "undertow" if self.undertow => Some(app.peek()),
            "meridian" | "ripple" | "sonar" if self.meridian => Some(app.peek()),
            "sandbox" if self.optics => app.optics_measure(),
            "bezel" if self.optics => Some(app.peek()),
            "reef" | "sling" if self.travel => Some(app.peek()),
            "beacon" if self.coast => Some(app.peek()),
            "umbra" if self.umbra => Some(app.peek()),
            "loom" if self.loom => Some(app.peek()),
            "imprint" if self.imprint => Some(app.peek()),
            "chamber" if self.loom && control=="ruler-stamp" => app.handoff_measure(),
            "harbor" | "postlight" if self.ferry => Some(app.peek()),
            _ => None,
        };
        let next = Layout { view, size, control, at, flight };
        if self.last.as_ref() != Some(&next) {
            self.last = Some(next);
            self.since = Some(app.interface_time());
        } else if self.since.is_some_and(|t| app.interface_time() - t >= if self.rates && view=="home" { 3.8 } else { 0.8 }) {
            // A hit target during a fade, resize or screen change is not
            // evidence the user can see or touch the settled control.
            self.since = None;
            // Explicit timed travel checks report the numeric preview and
            // another touch target. Never print player text or file contents.
            if self.acoustic && view == "chamber" && let Some(value) = next.flight.as_ref() {
                log::info!("PROBE acoustic {value}");
                if let Some([x,y,w,h])=app.spot("knock-map") {
                    for (name,fraction) in [("ear-start",0.25),("ear-end",0.75)] {
                        if let Some([a,b])=center([x+w*fraction-0.5,y,1.,h],size,scale) {
                            log::info!("PROBE hit {view} {name} {a} {b} {} {}",size.0,size.1);
                        }
                    }
                }
                for name in ["knock-back","sonar"] {
                    if let Some([a,b])=app.spot(name).and_then(|r|center(r,size,scale)) {
                        log::info!("PROBE hit {view} {name} {a} {b} {} {}",size.0,size.1);
                    }
                }
            }
            // Log only measured clocks, the visible cursor and enabled controls.
            // The blind game has no hidden site index to expose.
            if self.acoustic && view == "sonar" && let Some(value) = next.flight.as_ref() {
                log::info!("PROBE listening {value}");
                for name in ["ear-stage:1", "ear-pick:0", "ear-pick:2", "ear-pick:4", "ear-pick:6",
                    "ear-save", "ear-hunt", "ear-axis:0", "ear-axis:1", "ear-axis:2", "ear-axis:3",
                    "ear-sound:1", "ear-check", "ear-light:6", "ear-leave"] {
                    if let Some([a,b])=app.spot(name).and_then(|r|center(r,size,scale)) {
                        log::info!("PROBE hit {view} {name} {a} {b} {} {}",size.0,size.1);
                    }
                }
            }
            if self.documents {
                if view == "axiom" && let Some(value) = next.flight.as_ref() {
                    log::info!("PROBE guest {value}");
                }
                if control == "open-file"
                    && let Some(pt) = app.spot("close-inbox").and_then(|r| center(r, size, scale))
                {
                    log::info!("PROBE hit home close-inbox {} {} {} {}", pt[0], pt[1], size.0, size.1);
                }
            }
            if self.streams && view=="infall" && let Some(s) = &next.flight {
                log::info!("PROBE measure {view} {s}");
                for tag in ["flow-apart","flow-together","flow-next","flow-prev","flow-then","flow-sail","back"] {
                    if let Some([i,j])=app.spot(tag).and_then(|r|center(r,size,scale)){
                        log::info!("PROBE hit {view} {tag} {i} {j} {} {}",size.0,size.1);
                    }
                }
            }
            if self.dayfall && let Some(s) = &next.flight {
                if view == "explore" {
                    let raw=app.peek();
                    let Some(report)=raw.split_once(",\"day\":").and_then(|(_,d)|d.strip_suffix('}')) else {return};
                    log::info!("PROBE measure {view} {report}");
                    if let Some([x,y,w,h])=app.spot("sun-time") {
                        // A physical tap on the slider, approximately 409/720
                        // along its length. The clock still rounds the input.
                        if let Some([i,j])=center([x+w*(409./720.-0.5),y,w,h],size,scale){
                            log::info!("PROBE hit {view} sun-time {i} {j} {} {}",size.0,size.1);
                        }
                    }
                }else{
                    log::info!("PROBE measure {view} {s}");
                }
                for tag in ["sun-view","day-east","back"]{
                    if let Some([i,j])=app.spot(tag).and_then(|r|center(r,size,scale)){
                        log::info!("PROBE hit {view} {tag} {i} {j} {} {}",size.0,size.1);
                    }
                }
            }
            if self.wings && let Some(report) = &next.flight {
                log::info!("PROBE measure {view} {report}");
                for tag in ["flutter-zero","flutter-step:1","flutter-star:0","flutter-time","flutter-first",
                    "flutter-w","flutter-add","flutter-switch","flutter-try"] {
                    if let Some([i,j]) = app.spot(tag).and_then(|r|center(r,size,scale)) {
                        log::info!("PROBE hit {view} {tag} {i} {j} {} {}",size.0,size.1);
                    }
                }
            }
            if self.rates {
                // Stay on the actual home screen for several complete seconds.
                // A frame counter is sampled once per settled control, never
                // as part of Layout, or the target could never settle.
                if let Some(status) = &next.flight {
                    log::info!("PROBE measure {view} {status}");
                } else {
                    log::info!("PROBE measure {view} {{\"submitted\":{}}}", app.r.presented());
                }
                for tag in ["back","pace-clear","pace-cancel","pace-stall"] {
                    if tag != control && let Some([i,j]) = app.spot(tag).and_then(|r|center(r,size,scale)) {
                        log::info!("PROBE hit {view} {tag} {i} {j} {} {}",size.0,size.1);
                    }
                }
            }
            if self.fix && let Some(status) = &next.flight {
                log::info!("PROBE measure {view} {status}");
                // Report points inside the physical chart. These are clicks
                // in a live window and cannot call the inversion or the dial.
                if let Some([x,y,w,h]) = app.spot("call-curve")
                    && let Some([_,_,width,_]) = app.spot("call-minus") {
                    let pad = width * (10. / 48.);
                    for (tag,f) in [("early",0.235),("late",0.587)] {
                        if let Some([i,j]) = center([x+pad+f*(w-2.*pad)-0.5,y,1.,h],size,scale) {
                            log::info!("PROBE hit {view} {tag} {i} {j} {} {}",size.0,size.1);
                        }
                    }
                }
                for tag in ["call-pick:1","call-post:0","call-next","call-mail","call-hint","call-bridge","seal-pick","drop","back",
                    "walk-n","walk-e","walk-s","walk-w","walk-cross","walk-again","walk-return","walk-shadow","pause","wind-walk",
                    "shadow-undo","shadow-help","shadow-reset","shadow-t4","shadow-t8","shadow-t9",
                    "shadow-t25","shadow-t26","shadow-t27","shadow-t31","shadow-post",
                    "duet-reply","duet-copy","duet-file","duet-share",
                    "wind-head","wind-wipe","wind-sign","wind-send","wind-left","wind-right","wind-invert","wind-reset","wind-retry","wind-add","wind-post","ink-copy","ink-file","ink-share",
                    "call-seal","hand-turn:0","hand-turn:4","hand-hint","hand-undo","hand-exit"] {
                    if tag != control && let Some([i,j]) = app.spot(tag).and_then(|r|center(r,size,scale)) {
                        log::info!("PROBE hit {view} {tag} {i} {j} {} {}",size.0,size.1);
                    }
                }
            }
            if self.parallax && view == "explore" && let Some(status) = &next.flight {
                log::info!("PROBE measure {view} {status}");
                // Pick a physical position on each real slider. The survey
                // cannot write to either the date or distance setting.
                for (tag, ruler, fraction, inset) in [
                    ("seventh-night", "glass-nights", 6.5 / 12., 0.),
                    ("mark-36", "glass-dial", 31. / 115., 6.),
                    ("five-turns", "shelf-line", 4. / 7., 6.),
                    ("sixth-decade", "shelf-log", 5.5 / 6., 0.),
                    ("fifth-decade", "shelf-log", 4.5 / 6., 0.),
                ] {
                    if let Some([x,y,w,h]) = app.spot(ruler)
                        && let Some([i,j]) = center([x+inset+(w-2.*inset)*fraction-0.5,y,1.,h], size, scale) {
                        log::info!("PROBE hit {view} {tag} {i} {j} {} {}",size.0,size.1);
                    }
                }
                for tag in ["glass-shoot", "glass-view", "glass-rewind", "glass-library", "shelf-again", "shelf-more", "shelf-chart", "back"] {
                    if tag != control && let Some([i,j]) = app.spot(tag).and_then(|r|center(r,size,scale)) {
                        log::info!("PROBE hit {view} {tag} {i} {j} {} {}",size.0,size.1);
                    }
                }
            }
            if self.guide && let Some(status) = &next.flight {
                log::info!("PROBE measure {view} {status}");
                let hit = |name: &str| {
                    if let Some([x, y]) = app.spot(name).and_then(|r| center(r, size, scale)) {
                        log::info!("PROBE hit {view} {name} {x} {y} {} {}", size.0, size.1);
                    }
                };
                if view == "guide" {
                    for name in ["wiki-first", "wiki-practice", "wiki-contents", "wiki-pin", "wiki-mark", "wiki-search", "wiki-prev", "wiki-next", "wiki-exit"] {
                        hit(name);
                    }
                    for index in 0..64 {
                        hit(&format!("wiki-item:{index}"));
                    }
                } else if view == "relay" && self.lesson {
                    for name in ["step-next", "step-back", "show-step", "rate", "back"] {
                        hit(name);
                    }
                } else if view == "chamber" && self.room_guide {
                    hit("room-wiki");
                    if self.lesson {
                        hit("lesson");
                        hit("m4");
                    }
                } else if view == "righting" {
                    for name in ["keel-help", "keel-replay", "keel-next", "keel-prev", "keel-return",
                                 "keel-mail", "keel-undo", "keel-again", "keel-hint", "keel-invite", "keel-leave"] {
                        hit(name);
                    }
                    for index in 0..25 {
                        hit(&format!("keel-p:{index}"));
                    }
                } else if view == "twins" {
                    for name in ["twin-hint", "twin-help", "twin-prev", "twin-next", "twin-again", "twin-undo",
                                 "twin-dock", "twin-launch", "twin-mail", "twin-copy", "twin-link", "twin-file", "twin-reset"] {
                        hit(name);
                    }
                    for index in 0..24 {
                        hit(&format!("twin-port:{index}"));
                    }
                }
            }
            if (self.armillary || self.balance || self.narrows || self.caustic || self.returning) && let Some(value) = next.flight.as_ref() {
                log::info!("PROBE measure {view} {value}");
                let extra: &[&str] = match view {
                    "dark-star" => &[
                        "dark-stage:2", "dark-step:0", "dark-step:3", "dark-aim:2",
                        "dark-push:0", "dark-push:1", "dark-read", "dark-flip",
                        "dark-enter", "dark-recall",
                    ],
                    "caustic" => &[
                        "lens-task:1", "lens-task:4", "lens-task:5", "lens-x:0", "lens-x:1",
                        "lens-y:0", "lens-y:1", "lens-span:0", "lens-next", "lens-shoot",
                        "lens-guide", "lens-table", "lens-echo:7", "lens-echo:24",
                        "lens-recall", "lens-glass", "lens-guest", "lens-dock",
                    ],
                    "returning" => &[
                        "rift-task:3", "rift-task:5", "rift-task:6", "rift-path:0",
                        "rift-path:1", "rift-path:2", "rift-level:1", "rift-delay:0",
                        "rift-next", "rift-mark", "rift-recall", "rift-zero", "rift-guide",
                    ],
                    "narrows" => &[
                        "burn-trip:0", "burn-trip:2", "burn-trip:4", "burn-pin", "burn-axes",
                        "burn-angle:0", "burn-angle:1", "burn-speed:0", "burn-speed:1",
                        "burn-event", "burn-recall", "burn-zero", "burn-help",
                    ],
                    "armillary" => &[
                        "orbit-mode:1", "loop-stage:2", "port:1", "port:2", "port:0",
                        "port:12", "port:14", "orbit-swap", "orbit-undo", "orbit-recall",
                        "orbit-mode:2", "beam-stage:4", "port:4", "port:16", "port:21",
                        "port:15", "port:6", "port:8", "port:10",
                        "beam-keep", "phase-light", "beam-clear",
                        "orbit-mode:3", "post-example", "post-test", "post-send", "post-file",
                        "orbit-retry", "orbit-hint", "port:3", "port:22", "port:9",
                    ],
                    _ => &[],
                };
                for name in extra {
                    if let Some([x,y]) = app.spot(name).and_then(|r| center(r,size,scale)) {
                        log::info!("PROBE hit {view} {name} {x} {y} {} {}",size.0,size.1);
                    }
                }
            }
            if self.meridian && let Some(value)=next.flight.as_ref() {
                log::info!("PROBE parallax {view} {value}");
                let hit=|name:&str| {
                    if let Some(rect)=app.spot(name) && let Some([a,b])=center(rect,size,scale) {
                        if matches!(name, "wave-phase" | "star-focus") {
                            let [x,y,w,h]=rect.map(|n| (n*scale).round() as u32);
                            log::info!("PROBE area {name} {x} {y} {w} {h}");
                        }
                        log::info!("PROBE hit {view} {name} {a} {b} {} {}",size.0,size.1);
                    }
                };
                for name in ["star-print","star-post:4","star-dither","star-focus",
                    "wave-phase","wave-print","ear-pick:0","ear-pick:2","ear-save",
                    "plate-develop","plate-save","plate-adjust","plate-clear"] {
                    hit(name);
                }
                if control == "plate-back" {
                    for i in 0..16 { hit(&format!("plate-shift:{i}")); }
                    for i in 0..7 { hit(&format!("plate-depth:{i}")); }
                }
            }
            if self.undertow && view == "undertow" && let Some(value) = next.flight.as_ref() {
                log::info!("PROBE sounding {value}");
                for name in ["return-ears:1", "return-save", "return-grid", "return-duet", "duet-bars",
                    "duet-cut", "duet-confirm", "duet-next", "duet-exit"] {
                    if let Some(rect)=app.spot(name) && let Some([a,b])=center(rect,size,scale) {
                        if matches!(name, "return-grid" | "duet-bars") {
                            let [x,y,w,h]=rect.map(|n| (n*scale).round() as u32);
                            log::info!("PROBE area {name} {x} {y} {w} {h}");
                        }
                        log::info!("PROBE hit {view} {name} {a} {b} {} {}",size.0,size.1);
                    }
                }
            }
            if self.optics && view == "sandbox" && let Some(value) = next.flight.as_ref() {
                log::info!("PROBE ray {value}");
            }
            if self.umbra && view == "umbra" {
                if let Some(value) = next.flight.as_ref() {
                    log::info!("PROBE sky {value}");
                }
                if let Some([x,y,w,h]) = app.spot("sky-time") {
                    let [left,right,middle] = [x,x+w,y+h/2.].map(|n| (n*scale).round() as i32);
                    log::info!("PROBE dial {left} {right} {middle}");
                    for extra in ["west", "sky-minus", "sky-plus", "street"] {
                        if let Some(pt)=app.spot(extra).and_then(|r|center(r,size,scale)) {
                            log::info!("PROBE hit {view} {extra} {} {} {} {}",pt[0],pt[1],size.0,size.1);
                        }
                    }
                }
            }
            if self.coast && view == "beacon" {
                // Only fixed station numbers and physical quantities. Emit after
                // motion stops, together with the real dial at this window size.
                if let Some(value) = next.flight.as_ref() {
                    log::info!("PROBE tide {value}");
                }
                if let Some([x,y,w,h]) = app.spot("beacon-time") {
                    let [left,right,middle] = [x,x+w,y+h/2.].map(|n| (n*scale).round() as i32);
                    log::info!("PROBE dial {left} {right} {middle}");
                    for extra in ["beacon-less", "beacon-more", "beacon-undo", "beacon-backtime"] {
                        if let Some(pt)=app.spot(extra).and_then(|r|center(r,size,scale)) {
                            log::info!("PROBE hit {view} {extra} {} {} {} {}",pt[0],pt[1],size.0,size.1);
                        }
                    }
                }
            }
            if self.imprint && view == "imprint" {
                if let Some(value) = next.flight.as_ref() {
                    log::info!("PROBE crystal {} {} {value}", size.0, size.1);
                }
                for extra in ["cast-up:0", "cast-down:1", "cast-up:2"] {
                    if let Some(pt) = app.spot(extra).and_then(|r| center(r, size, scale)) {
                        log::info!("PROBE hit {view} {extra} {} {} {} {}", pt[0], pt[1], size.0, size.1);
                    }
                }
            }
            if self.loom {
                if let Some(value) = next.flight.as_ref() {
                    log::info!("PROBE weave {value}");
                }
                let extras:&[&str]=match control {
                    "loom-play"=>&["loom-send"],
                    "ruler-stamp"=>&["ruler-port:0","ruler-port:3","ruler-port:2","ruler-port:5","ruler-port:4","ruler-port:1"],
                    _=> &[],
                };
                for extra in extras {
                    if let Some(pt)=app.spot(extra).and_then(|r| center(r,size,scale)) {
                        log::info!("PROBE hit {view} {extra} {} {} {} {}",pt[0],pt[1],size.0,size.1);
                    }
                }
            }
            if self.ferry {
                if let Some(value) = next.flight.as_ref() {
                    let name=if view=="postlight" {"post"} else {"ferry"};
                    log::info!("PROBE {name} {value}");
                }
                let extras: &[&str] = match view {
                    "harbor" => &["ferry-rule","ferry-axis:2","ferry-inc","ferry-post"],
                    "postlight" => &["post-letter:1","post-back"],
                    "sandbox" if control=="menu" => &["back"],
                    _ => &[],
                };
                for extra in extras {
                    if let Some(pt) = app.spot(extra).and_then(|r| center(r, size, scale)) {
                        log::info!("PROBE hit {view} {extra} {} {} {} {}", pt[0],pt[1],size.0,size.1);
                    }
                }
            }
            if self.travel {
                if view == "journey" {
                    log::info!("PROBE journey {}", app.peek());
                    if let Some(pt) = app.spot("postmark").and_then(|r| center(r, size, scale)) {
                        log::info!("PROBE hit journey postmark {} {} {} {}", pt[0], pt[1], size.0, size.1);
                    }
                } else {
                    if let Some(measure) = app.handoff_measure() {
                        log::info!("PROBE measure {measure}");
                    }
                    if view == "reef" && let Some(value) = next.flight.as_ref() {
                        log::info!("PROBE reef {} {} {value}", size.0, size.1);
                    }
                    if view == "sling" && let Some(value) = next.flight.as_ref() {
                        log::info!("PROBE shot {value}");
                    }
                    let extras: &[&str] = match (view, control) {
                        ("reef", "reef-send") => &["reef-more"],
                        ("braid", "seam-back") => &["sling"],
                        ("sling", "shot-back") => &["shot-room:2", "shot-fire"],
                        ("home", "table") => &["inbox", "studio", "braid"],
                        ("studio", "back") => &["echo"],
                        ("chamber", "m0") => &["relay"],
                        _ => &[],
                    };
                    for extra in extras {
                        if let Some(pt) = app.spot(extra).and_then(|r| center(r, size, scale)) {
                            log::info!("PROBE hit {view} {extra} {} {} {} {}", pt[0], pt[1], size.0, size.1);
                        }
                    }
                }
            }
            if self.optics && view == "bezel" && let Some(value) = next.flight.as_ref() {
                log::info!("PROBE clock {value}");
            }
            if view == "home" && control == "letter"
                && let Some([x, y]) = app.spot("wiki").and_then(|r| center(r, size, scale))
            {
                log::info!("PROBE hit home wiki {x} {y} {} {}", size.0, size.1);
            }
            log::info!("PROBE hit {view} {control} {} {} {} {}", at[0], at[1], size.0, size.1);
            if self.optics {
                let extras: &[&str] = match view {
                    "sandbox" => &["photon-clock"],
                    "bezel" => &["echo-room:2", "echo-back"],
                    _ => &[],
                };
                for extra in extras {
                    if let Some([x, y]) = app.spot(extra).and_then(|r| center(r, size, scale)) {
                        log::info!("PROBE hit {view} {extra} {x} {y} {} {}", size.0, size.1);
                    }
                }
            }
            #[cfg(target_os = "ios")]
            if view == "home" { crate::simulator::ready() }
        }
    }
}

fn center([x, y, w, h]: [f32; 4], (pw, ph): (u32, u32), scale: f32) -> Option<[u32; 2]> {
    let [a, b] = [x + 0.5 * w, y + 0.5 * h].map(|c| (c * scale).round());
    (w > 0. && h > 0. && scale > 0. && (0.0..pw as f32).contains(&a) && (0.0..ph as f32).contains(&b))
        .then_some([a as u32, b as u32])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn touch_the_actual_control_center_in_physical_pixels() {
        let at = [50.0, 16.0, 89.0, 32.0];
        assert_eq!(center(at, (1080, 2160), 2.75), Some([260, 88]));
        assert_eq!(center(at, (108, 216), 2.75), None);
        assert_eq!(center(at, (1080, 2160), f32::NAN), None);
    }
}
