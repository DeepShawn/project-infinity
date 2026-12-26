import { existsSync } from 'node:fs'
import { defineConfig, devices } from '@playwright/test'

/**
 * These browsers draw in software, so the tests prove that the game works, not how fast it is.
 * Real phones are listed in docs/review/devices.md.
 */
const family = process.env.BROWSER ?? 'chromium'
const local = '/opt/pw-browsers/chromium'
const chromium = {
  browserName: 'chromium' as const,
  // The whole browser, not the "headless shell": only that one can take pictures of a WebGPU canvas.
  ...(existsSync(local) ? {} : { channel: 'chromium' }),
  launchOptions: {
    // Without this, a browser started from a bare shell cannot write Chinese file names.
    env: { ...(process.env as Record<string, string>), LC_ALL: 'C.UTF-8' },
    ...(existsSync(local) ? { executablePath: local } : {}),
    args: ['--headless=new', '--no-sandbox', '--enable-unsafe-webgpu', '--enable-features=Vulkan', '--ignore-gpu-blocklist'],
  },
}
// Bound both software backends to the browser's own driver, independent
// of a host's native Vk installation. Capturing the compositor itself needs
// an actual Chromium window. CI provides it with Xvfb.
const gpuEnv: Record<string, string> = { ...chromium.launchOptions.env }
delete gpuEnv.VK_DRIVER_FILES
delete gpuEnv.VK_ICD_FILENAMES
const webgpu = { ...chromium, headless: false, launchOptions: {
  ...chromium.launchOptions, env: gpuEnv, headless: false, args: [
    ...chromium.launchOptions.args.filter(v => v !== '--headless=new'),
    '--enable-unsafe-swiftshader', '--use-vulkan=swiftshader', '--use-angle=swiftshader',
    '--use-webgpu-adapter=swiftshader', '--disable-vulkan-surface',
  ],
} }
const phone = { ...devices['Pixel 7'], deviceScaleFactor: 1 }
const apple = { ...devices['iPhone 14'], deviceScaleFactor: 1 }

export default defineConfig({
  testDir: 'tests',
  outputDir: 'test-results',
  // The machines of GitHub draw one or two pictures a second.
  timeout: process.env.CI ? 200_000 : 90_000,
  expect: { timeout: process.env.CI ? 60_000 : 20_000 },
  workers: process.env.CI ? 2 : 3,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [['list'], ['html', { open: 'never' }]] : 'list',
  use: { baseURL: 'http://localhost:4173/project-infinity/', trace: 'off' },
  // Served from a folder, like on GitHub Pages.
  webServer: { command: 'node serve.mjs 4173 /project-infinity/', url: 'http://localhost:4173/project-infinity/', reuseExistingServer: !process.env.CI },
  projects: family === 'webkit'
    ? [{ name: 'iphone-webgl', use: { ...apple, browserName: 'webkit' } }]
    : [
        { name: 'phone-webgl', use: { ...phone, ...chromium } },
        { name: 'phone-webgpu', use: { ...phone, ...webgpu, viewport: { width: 320, height: 568 } }, grep: /@gpu/ },
        { name: 'small-phone', use: { ...phone, ...chromium, viewport: { width: 320, height: 568 } }, grep: /@layout/ },
        { name: 'sideways', use: { ...phone, ...chromium, viewport: { width: 844, height: 390 } }, grep: /@layout/ },
        { name: 'tablet', use: { ...devices['iPad (gen 7)'], ...chromium, deviceScaleFactor: 1, isMobile: true }, grep: /@layout/ },
        { name: 'desktop', use: { ...chromium, viewport: { width: 1280, height: 720 }, hasTouch: false }, grep: /@layout|@desktop/ },
      ],
})
