/* global DOMParser, document */

import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import process from "node:process"

import "./site-dom.js"
import { describe, expect, it, vi } from "bun:test"

import {
  applyDownloadTarget,
  detectDownloadTarget,
  initDownloadExperience,
  resolveDownloadTarget,
} from "../site/downloads.js"

describe("GitHub Pages platform download selection", () => {
  it("selects the Apple Silicon DMG for macOS", () => {
    const target = resolveDownloadTarget({
      userAgentData: { platform: "macOS" },
      userAgent: "Mozilla/5.0",
    })

    expect(target).toMatchObject({
      status: "supported",
      platform: "macos",
      url: "https://github.com/NakiriYuuzu/Yuzora/releases/latest/download/Yuzora-macos-aarch64.dmg",
    })
  })

  it("selects the x64 installer for Windows", () => {
    expect(resolveDownloadTarget({ userAgentData: { platform: "Windows" } })).toMatchObject({
      status: "supported",
      platform: "windows",
      url: "https://github.com/NakiriYuuzu/Yuzora/releases/latest/download/Yuzora-windows-x64-setup.exe",
    })
  })

  it("rejects confirmed Intel Macs without mistaking the shared MacIntel user agent for hardware", () => {
    expect(resolveDownloadTarget({ userAgentData: { platform: "macOS", architecture: "x86", bitness: "64" } }))
      .toMatchObject({ status: "unsupported-architecture", platform: "macos", url: null })
    expect(resolveDownloadTarget({ platform: "MacIntel", userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X)" }))
      .toMatchObject({ status: "supported", platform: "macos", url: expect.stringContaining("macos-aarch64") })
  })

  it.each([
    {
      name: "Android",
      navigator: {
        userAgentData: { mobile: true, platform: "Android" },
        userAgent: "Mozilla/5.0 (Linux; Android 16)",
      },
    },
    {
      name: "ChromeOS",
      navigator: { userAgent: "Mozilla/5.0 (X11; CrOS x86_64 16093.45.0)" },
    },
    {
      name: "iPadOS",
      navigator: { platform: "MacIntel", maxTouchPoints: 5 },
    },
    {
      name: "Linux desktop",
      navigator: { platform: "Linux x86_64" },
    },
  ])("does not offer a desktop installer to $name", ({ navigator }) => {
    expect(resolveDownloadTarget(navigator)).toMatchObject({
      status: "unsupported",
      platform: null,
      url: null,
    })
  })

  it("does not offer the x64 installer to Windows on ARM", () => {
    expect(
      resolveDownloadTarget({
        userAgentData: { platform: "Windows", architecture: "arm", bitness: "64" },
      }),
    ).toMatchObject({
      status: "unsupported-architecture",
      platform: "windows",
      url: null,
    })
  })

  it("uses high-entropy architecture data before choosing an installer", async () => {
    const getHighEntropyValues = vi.fn().mockResolvedValue({
      architecture: "arm",
      bitness: "64",
    })

    const target = await detectDownloadTarget({
      userAgentData: {
        platform: "Windows",
        mobile: false,
        getHighEntropyValues,
      },
    })

    expect(getHighEntropyValues).toHaveBeenCalledWith(["architecture", "bitness"])
    expect(target).toMatchObject({
      status: "unsupported-architecture",
      platform: "windows",
      url: null,
    })
  })

  it("falls back to platform detection when high-entropy data is unavailable", async () => {
    const target = await detectDownloadTarget({
      userAgentData: {
        platform: "Windows",
        mobile: false,
        getHighEntropyValues: vi.fn().mockRejectedValue(new Error("not available")),
      },
    })

    expect(target).toMatchObject({
      status: "supported",
      platform: "windows",
      url: "https://github.com/NakiriYuuzu/Yuzora/releases/latest/download/Yuzora-windows-x64-setup.exe",
    })
  })

  it("turns the primary CTA into the detected installer and marks one recommended row", () => {
    document.body.innerHTML = `
      <a id="primary-download" href="#download">Download</a>
      <span id="download-device-note" data-status="detecting">
        <span data-device-message="macos">macOS</span>
        <span data-device-message="unknown">Unknown</span>
      </span>
      <a data-platform-download="macos"><span data-recommended-badge hidden>Recommended</span></a>
      <a data-platform-download="windows"><span data-recommended-badge hidden>Recommended</span></a>
    `

    const target = resolveDownloadTarget({ userAgentData: { platform: "macOS" } })
    applyDownloadTarget(target, document)

    expect(document.querySelector("#primary-download")?.getAttribute("href")).toBe(
      "https://github.com/NakiriYuuzu/Yuzora/releases/latest/download/Yuzora-macos-aarch64.dmg",
    )
    expect(
      document.querySelector("[data-platform-download='macos']").classList.contains("is-recommended"),
    ).toBe(true)
    expect(
      document.querySelector("[data-platform-download='macos']")?.getAttribute("aria-current"),
    ).toBe("true")
    expect(
      document.querySelector("[data-platform-download='windows']").classList.contains("is-recommended"),
    ).toBe(false)
    expect(document.querySelector("[data-device-message='macos']").hasAttribute("hidden")).toBe(false)
    expect(document.querySelector("[data-device-message='unknown']").hasAttribute("hidden")).toBe(true)
  })

  it("initializes the download experience from the browser navigator", async () => {
    document.body.innerHTML = `
      <a id="primary-download" href="#download">Download</a>
      <span id="download-device-note">
        <span data-device-message="windows">Windows</span>
        <span data-device-message="unknown">Unknown</span>
      </span>
      <a data-platform-download="windows"><span data-recommended-badge hidden>Recommended</span></a>
    `

    await initDownloadExperience({ userAgentData: { platform: "Windows" } }, document)

    expect(document.querySelector("#primary-download")?.getAttribute("href")).toBe(
      "https://github.com/NakiriYuuzu/Yuzora/releases/latest/download/Yuzora-windows-x64-setup.exe",
    )
    expect(document.querySelector("[data-device-message='windows']").hasAttribute("hidden")).toBe(false)
  })

  it("wires the published Pages markup to the platform-aware download flow", async () => {
    const html = readFileSync(resolve(process.cwd(), "site/index.html"), "utf8")
    const page = new DOMParser().parseFromString(html, "text/html")

    await initDownloadExperience({ userAgentData: { platform: "Windows" } }, page)

    expect(page.querySelector("#primary-download")?.getAttribute("href")).toBe(
      "https://github.com/NakiriYuuzu/Yuzora/releases/latest/download/Yuzora-windows-x64-setup.exe",
    )
    expect(
      page.querySelector("[data-platform-download='windows']")?.classList.contains("is-recommended"),
    ).toBe(true)
    expect(page.querySelector("[data-device-message='windows']")?.hasAttribute("hidden")).toBe(false)
    expect(page.querySelector("[data-platform-download='linux']")).toBeNull()
    expect(page.querySelector('script[type="module"][src="./app.js?v=0.1.10"]')).not.toBeNull()
    expect(readFileSync(resolve(process.cwd(), "site/app.js"), "utf8")).toContain(
      'from "./downloads.js?v=0.1.10"',
    )
  })

  it("keeps manual platform selection usable before JavaScript runs", () => {
    const html = readFileSync(resolve(process.cwd(), "site/index.html"), "utf8")
    const page = new DOMParser().parseFromString(html, "text/html")

    expect(page.querySelector("#primary-download")?.getAttribute("href")).toBe("#download")
    expect(page.querySelector("#download-device-note")?.getAttribute("data-status")).toBe("unknown")
    expect(page.querySelector("[data-device-message='unknown']")?.hasAttribute("hidden")).toBe(false)
  })
})
