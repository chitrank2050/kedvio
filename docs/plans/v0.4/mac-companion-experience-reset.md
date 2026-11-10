# Kedvio native app design and delivery plan

**Approved scope revision:** [Mac app product specification](mac-app-product-spec.md) consolidates the newly requested CLI-first/app-first installation, task-oriented navigation and CLI capability coverage. The user approved it on November 10, 2026; do not mix its unimplemented requirements with the acceptance record for this earlier design.

**Status — 2026-11-09:** native implementation authorized by the user's request to finish the remaining issues. The candidate implements shared setup/navigation, app-wide appearance, readiness, measurement grouping and review safeguards. See [implementation evidence](../../evaluations/mac-companion/2026-11-09-native-reset.md) for checks and outstanding acceptance. Earlier HTML and material specimens are historical references. Work stays in PR #31, targeting the v0.4 scope; no merge, release, manifest bump or manual changelog changes.

**Intent:** an optional, lightweight native dashboard and integration manager over Kedvio’s independent CLI. Someone should understand what is installed, which clients are configured, what was actually measured and what to do next without choosing a workspace or knowing CLI terminology.

**Scope:** plan the complete experience together: identity, colors, themes, materials, typography, geometry, controls, interaction, motion, all screens, lifecycle, exceptional states, accessibility, resource limits and native acceptance. Rebuild the presentation where necessary; retain proven Rust capabilities, safe review/apply, durable CLI ownership and single-instance behavior. SwiftUI/AppKit remain the product UI. No further HTML prototype or separate design app is required.

## 1. What this corrects

We previously changed components before settling the whole experience. A green tint became a substitute for material depth; onboarding handed people to another setup screen; empty measurements occupied too much space; and a browser reference created another translation step. Passing Rust tests did not establish native visual quality. Earlier native captures also showed a white titlebar patch against the dark shell: host/chrome consistency is an explicit acceptance issue, not something to overlook because the content renders.

The reset is successful when the actual app is coherent, understandable and visually composed in normal use, with one source of truth for decisions and evidence from one final app build. “2027 ready” describes current native conventions, legibility, responsive interaction and restraint. It is not a license to invent an iOS 27 style guide or reproduce phone controls on a Mac.

## 2. Reference comparison and evidence limits

Research refreshed 2026-11-09. ExtraHeadroom refers specifically to [gglucass/headroom-desktop](https://github.com/gglucass/headroom-desktop) and [extraheadroom.com](https://extraheadroom.com/), not unrelated repositories named Headroom. Prior live inspection and the user’s onboarding screenshots cover the installed 0.9.55 experience; current vendor screenshots may represent a later build. Other entries below are documented reference patterns from primary sources, not claims that we installed and exhaustively tested those applications.

| Reference and evidence                                                                                                                                                | Useful pattern                                                                   | Kedvio decision                                                                                      | Boundary / cost                                                                                                                                                            |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| ExtraHeadroom: prior live review, supplied onboarding images, [current dashboard reference](https://extraheadroom.com/assets/screenshots/app-dashboard-9344b4f8.webp) | A cohesive installation journey, clear progress and a visually related dashboard | One connection → client/mechanism → reviewed apply → verified result journey; same tokens throughout | Keep setup useful and short. Do not copy its marketing percentages, monetization, account model or processing architecture. Its claims do not substantiate Kedvio savings. |
| [Apple materials guidance](https://developer.apple.com/design/human-interface-guidelines/materials)                                                                   | Glass distinguishes functional navigation/control layers from content            | System navigation/popover chrome with stable reading layers                                          | Dense reports, paths and errors must remain legible on changing backgrounds. No glass on every card.                                                                       |
| [Apple onboarding guidance](https://developer.apple.com/design/human-interface-guidelines/onboarding)                                                                 | Optional, contextual introduction                                                | First screen performs the connection decision; Back/Skip and an existing-user short path             | No mandatory tour, repeated benefit cards or permission requests before they are needed.                                                                                   |
| [Raycast settings](https://manual.raycast.com/settings)                                                                                                               | Organized settings and explicit menu-bar preferences                             | Group installation, appearance and report preferences; advanced connection details disclose locally  | No command palette, account area or large extension catalog added to this scope.                                                                                           |
| [iStat Menus](https://bjango.com/mac/istatmenus/)                                                                                                                     | Glanceable menu information with deeper detail available                         | Menu contains useful readiness/actions immediately; details open the relevant native section         | Kedvio does not inherit continuous monitoring, crowded gauges or customizable themes. No chart without actual supporting data.                                             |
| [CleanMyMac Menu](https://macpaw.com/support/cleanmymac/knowledgebase/cleanmymac-menu)                                                                                | Quick monitor summary connects to a detailed view                                | Every client/measurement shortcut has an intelligible destination                                    | Do not infer an overall “health score” or adopt its background monitoring.                                                                                                 |
| [CleanShot Quick Access](https://cleanshot.com/features#quick-access-overlay)                                                                                         | Copy/save actions appear beside a completed artifact                             | Pack preview owns Copy/Export and local feedback                                                     | No global capture overlay or floating result window.                                                                                                                       |

These references test particular decisions; popularity and attractive screenshots are not proof of usability. Our comparison criterion is task completion with truthful states, not whether Kedvio looks identical to another app. Vendor reference pages do not establish their animation timing, accessibility quality or energy use; those remain unverified and are not copied as facts.

## 3. Alternatives and selected direction

| Direction                                                                                             | Benefit                                                                        | Cost / verdict                                                                                                       |
| ----------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------- |
| **Native utility, selected:** neutral content, system materials in chrome, restrained indigo emphasis | Fits macOS, keeps information legible, supports keyboard and older OS versions | Compositor output varies by OS and desktop; acceptance must assess native rendering rather than HTML pixel equality. |
| Glass-heavy custom dashboard                                                                          | Strong first impression in a controlled screenshot                             | Text contrast, layered noise and rendering cost are harder to control. Rejected as the default.                      |
| Custom opaque cross-platform dashboard                                                                | Highly predictable pixels                                                      | Recreates desktop behaviors and increases visual distance from macOS. Rejected for this native app.                  |

The visual character is calm and precise: generous alignment, compact controls, confident headings, quiet containers and selective depth. No all-green canvas, gradients behind metrics, repeated pills, enormous empty cards, decorative trend plots or dashboard marketing copy.

## 4. Product boundaries and truth model

The app is optional. CLI onboarding and configuration continue independently; closing or uninstalling the app does not remove the durable CLI or configured integrations. Core operations exit; opted-in MCP sessions are client-launched stdio sessions. No app proxy, detached service, periodic provider polling or new UI runtime.

Four independent dimensions remain visible: **CLI availability/compatibility**, **client configuration**, **observed activity**, and **measurement consent/data freshness**. Configuration verified does not mean a client is currently running, an invocation happened, tokens were reduced, or money was saved. Missing data is not zero. Cache-read observations and estimated output reduction remain separate measures.

Supported client surfaces stay Claude Code, Codex, OpenCode, VS Code and Antigravity, with only mechanisms the core reports as supported. Other IDEs remain parked. This design does not authorize new capabilities or consent mechanisms. Existing [core ownership and safety architecture](mac-companion-design.md) remains authoritative.

## 5. Theme and color system

**Default: follow System.** Appearance offers System, Light and Dark as an app-local preference. A choice affects all Kedvio windows, sheets and menu content consistently, never the Mac’s global appearance. Respect system accent conventions for native controls/focus; use indigo for primary actions, neutral fills for navigation selection and green only for verified success. Appearance cannot enable collection or change integration configuration.

These are named **opaque sRGB targets**, not arbitrary component-local colors. Native semantic chrome and its system foregrounds adapt to appearance; the targets define content surfaces and solid fallbacks. Any divergence requires a recorded accessibility/platform reason, not ad hoc styling.

| Token            | Light     | Dark      | Meaning                                                        |
| ---------------- | --------- | --------- | -------------------------------------------------------------- |
| Canvas           | `#F5F5F4` | `#202123` | Quiet page ground                                              |
| Reading surface  | `#FFFFFF` | `#2B2C30` | Report, preview and grouped content                            |
| Primary text     | `#202127` | `#F4F4F6` | Titles, values and actions                                     |
| Secondary text   | `#565962` | `#C3C5CF` | Essential supporting copy                                      |
| Quiet separator  | `#D2D4D8` | `#51535A` | Decorative grouping, never the only essential control boundary |
| Control boundary | `#7C808A` | `#8A8D99` | Where a custom control needs a visible boundary                |
| Brand action     | `#4B48C6` | `#BAB8FF` | Primary action or deliberate emphasis                          |
| On brand action  | `#FFFFFF` | `#24205B` | Primary button foreground                                      |
| Selected fill    | `#E5E6EB` | `#373941` | Selected navigation / related tool shortcut                    |
| Verified success | `#18704C` | `#86D4A8` | Confirmed status, always accompanied by text and symbol        |
| Warning text     | `#825214` | `#EBC58B` | Needs attention, with symbol and text                          |
| Error text       | `#B42318` | `#FDA29B` | Failure, with affected action and recovery                     |

Rules: accent is not universal health; configured uses a check plus precise text, not a bright success card. Unknown uses a dash or explicit label, not a zero. Avoid reducing opacity on essential labels to manufacture hierarchy. Disabled appearance comes from native control behavior, not turning an actionable error into unreadable gray. Native keyboard focus remains visible independently of brand accent.

Opaque primary/secondary pairs on reading surfaces measure 16.05:1/7.00:1 in light and 12.70:1/8.11:1 in dark. These calculations do not qualify a translucent backdrop. Check actual composed normal text at ≥4.5:1 and essential custom-control/focus boundaries at ≥3:1; large text at ≥3:1. Native high-contrast settings must strengthen the whole composition.

## 6. Material, translucency and depth

The approved polish pass confines the native material to the navigation rail. The content canvas, task header, reading groups and operation banner are opaque. One subdued `NSVisualEffectView` sidebar backdrop supplies context without making report legibility depend on the desktop. Reduced transparency and increased contrast use an opaque sidebar. The unused custom glass modifier has been removed; no macOS 26-only glass API is needed.

| Layer                | Current treatment                                   | Reduced transparency / increased contrast             |
| -------------------- | --------------------------------------------------- | ----------------------------------------------------- |
| Pack titlebar        | Native AppKit window chrome                         | Follow system treatment                               |
| Sidebar/navigation   | One subdued native sidebar material                 | Opaque sidebar, selected fill and stronger boundaries |
| Panel canvas/header  | Opaque semantic canvas                              | Same opaque canvas                                    |
| Report/preview/group | Opaque semantic reading surface                     | Same surface, stronger boundaries                     |
| Inline review        | Opaque content; scrolling effects and fixed actions | Same reading hierarchy and native focus               |
| Controls             | Native inputs/pickers plus shared button styling    | Standard interaction behavior and stronger boundaries |

No clear-glass variant by default: Kedvio has dense text, not rich media. No nested glass surfaces, manually painted reflections, animated glow, stacked background blur or custom shadow on every group. Native window/popover shadow supplies elevation; content groups use fill and optional hairline. The rail adds a neutral backing to subdue its material. Composed rail contrast still needs testing in both appearances; dense text remains on opaque content surfaces.

Translucency is most perceptible around chrome and quiet areas; data stays stable. Test bright white, dark, saturated and busy desktop backgrounds. A white titlebar patch, double border, muddy text, opaque rectangle around rounded corners or inconsistent active/inactive treatment fails acceptance. Pixel-identical tint across OS versions is not a requirement; matching hierarchy and legibility is.

## 7. Typography, iconography and geometry

Use system SF typography and SF Symbols, no downloaded fonts or icon library. Native text rendering determines optical metrics; do not draw labels or traffic lights manually.

| Role                              | Proposed default                                                                              |
| --------------------------------- | --------------------------------------------------------------------------------------------- |
| Page / setup title                | 24 pt semibold, natural line height; one per screen                                           |
| Section title                     | 14 pt semibold                                                                                |
| Introduction                      | 14 pt regular, concise, naturally wrapping                                                    |
| Body / control                    | 13 pt regular or native control font                                                          |
| Essential supporting text         | 12 pt regular with full contrast                                                              |
| Nonessential timestamp / metadata | 11 pt minimum; never the sole source of state                                                 |
| Primary measurement               | 28–32 pt semibold, tabular digits where useful; unit stays adjacent                           |
| Technical path / preview          | 12 pt system monospace; selectable, bounded scrolling, full value accessible                  |
| Icons                             | 18 pt navigation, 16 pt content rows, consistent medium weight; status symbol always has text |

Spacing scale: 4/8/12/16/20/24 points, owned by `DesignTokens.swift`. Page inset 20; card inset 16; major section gap 24; related controls 8–12; shared content rows use 16 horizontal and 12 vertical insets. Content icon tiles are 32 points with 16-point medium symbols; navigation uses 18-point medium symbols. Feature icons use a 44-point tile. Group/selection radius 12 and custom control radius 8; native system controls keep their platform shape. No pill-shaped container unless its content/function benefits. One-pixel hairlines respect backing scale. Rounded groups do not stack inside other rounded groups without a distinct semantic boundary.

Pack uses a 1040 × 700 pt preferred window and 720 × 540 minimum; routine work remains in the panel described below. Two-line content rows are content-driven. Custom desktop buttons share a 32-point minimum height and the same padding, hover, pressed and disabled treatment; multiline labels can grow. One main scroll owner; fixed footers cannot cover focus or the last row. Longer labels, paths and localization may grow rows rather than shrink fonts.

Readings share a compact group; stack below 640 pt available reading width. Pack options and preview stack below 760 pt available width. At minimum size, content may scroll; navigation and primary task controls remain available. At larger sizes, cap prose reading width near 680 pt and expand useful preview space rather than stretching paragraphs or creating larger empty cards.

Menu geometry follows the menu-first amendment below: up to 760 × 600 pt, clamped to the host display. Scrolling belongs to the task body; navigation stays available. Test notch, menu-bar auto-hide, multiple displays and changed desktop appearance.

### Identity and small-screen chrome

Retain the Kedvio K identity; this scope is not a logo redesign. The app icon uses the existing mark with platform-appropriate assets, never a web-font glyph. The status item uses one crisp monochrome template glyph, readable in both menu-bar appearances and at Retina/non-Retina scales. No colored savings number, animated badge or extra icon per feature. Do not imply background optimization simply because the icon exists.

The identity mark appears in the navigation rail; compact setup does not repeat it in its task header. Content headers name the task. Use SF Symbols for client/mechanism functions unless a licensed, consistent provider asset already exists; do not mix unrelated logo styles or rely on logo recognition for labels. Tooltips supplement icon-only controls; they do not replace accessible names. Keep the existing native traffic lights and titlebar behavior.

## 8. Information architecture and window lifecycle

The menu panel is the main interface, following the user's approved menu-first amendment on 2026-11-09. Overview, measurement details, client configuration, Settings, Diagnostics and first-run setup stay inside it. Client shortcuts select their controls in place; Back returns from a client to the integration list. Persistent labeled navigation switches routine destinations without returning home. There is no Open Overview handoff.

Only **Pack context…** creates a standalone window, lazily, and repeated requests reuse it. Ordinary launch and application reopen create no main window. The status item remains available with no persistent Dock icon. Closing Pack leaves the panel, core and configured integrations available; Quit ends the app without uninstalling anything.

Reviews replace panel content with bounded inline effects and fixed Cancel/Apply controls. Review expiry and explicit regeneration remain enforced. Closing the panel neither applies nor cancels a review. App-owned navigation, setup and grant drafts survive dismissal; operation completion is reconciled when the panel reappears. No detached process, extra scene, or third-party menu-control dependency is introduced.

Following installed Headroom reference inspection, the panel is up to 760 × 600 points, with an 82-point persistent navigation rail and a shared task header. Its dimensions are bounded by the host window’s display, not the global pointer. At less than 560 points in either panel dimension, a compact horizontal navigation strip replaces the rail. Task bodies scroll; review actions stay outside their scroll region. Pack remains a separate tool window. Earlier full-window compositions are historical and superseded by this amendment.

## 9. Readiness and shared states

Priority: running operation → missing/incompatible trusted CLI → partial/unverified recovery → drifted configuration → first supported setup → configured readiness. Exactly one relevant primary action; Refresh stays secondary. Missing measurements never outrank a configuration/recovery action. Configured readiness may be a short line without a large call-to-action.

| State                     | Required presentation                                             | Action                                                          |
| ------------------------- | ----------------------------------------------------------------- | --------------------------------------------------------------- |
| No compatible CLI         | “Connect Kedvio” + purpose and selected/detected distinction      | Review connection/install                                       |
| Not configured            | Client/mechanism name and “Not configured”                        | Set up…                                                         |
| Configured                | “Configuration verified”; activity reported separately            | Review settings/details                                         |
| Drifted                   | “Configuration changed” beside affected mechanism                 | Review repair…                                                  |
| Partial / unverified      | What succeeded, what could not be confirmed                       | Inspect current state and regenerate review; never blind replay |
| Collection off            | “Measurements are off. Integrations work independently.”          | Measurement information                                         |
| Enabled, no data          | “No readings yet” with scope                                      | Refresh / relevant help                                         |
| Known zero                | Actual zero plus observed scope/count                             | Details                                                         |
| Partial readings          | Available source plus explicitly missing source                   | Source details                                                  |
| Stale                     | Retain last successful values and timestamp; label failed refresh | Retry                                                           |
| Unsupported / unavailable | Specific reason; never cosmetic healthy status                    | Supported recovery/help                                         |

Refresh preserves previous values, route, scroll position and focus. No spinner for “not configured.” Running state means an actual operation is running. Errors stay near the affected action and keep a recovery path; no toast-only failures or repeated wall of diagnostic prose.

## 10. Screen-by-screen composition and actions

### Overview

Header: Overview + short scope, secondary Refresh. Then a compact readiness/action row only as warranted. Next, one reading group with independent output-reduction and prompt-cache summaries, only as data permits. Then a compact client-readiness list and an optional Pack context shortcut. No duplicate setup banner and setup section. Empty readings collapse to one concise explanation; no blank charts or synthetic activity feed.

Values explain source, units, scope and freshness. Monetary estimates appear only if an existing core result supports their model/rate assumptions, visible in details. They are estimates, not a claim of actual bill savings. No fabricated demonstration values in normal acceptance screenshots.

### Menu panel

Persistent navigation provides Overview, Integrations and Measurements; Pack, Diagnostics and Settings remain reachable below. Quit belongs to More actions. A shared header names the destination and offers Refresh. Overview composes readiness → side-by-side output/cache readings when space permits → all five grouped client rows. Unknown readings remain dashes; no synthetic chart or billing claim is introduced. Client rows open the selected client in place.

### First launch and setup

Setup uses its own compact task header inside the shared panel; navigation remains visible. First step already asks the useful question: connect a trusted existing CLI or review a bundled durable installation. Detected executables are candidates, not automatically trusted/executed. Explain independent CLI ownership in one sentence; show paths in details.

After connection verification, select client and supported mechanism in the same journey. Keep grants next to the mechanism that needs them. Review actual effects inline in the panel; Apply owns progress and verification. Result states what was configured, what the mechanism enables, what has not been observed, and the next supported action in the client. **Overview** finishes; Pack context is secondary. No fabricated launch-client button.

Back edits earlier drafts and invalidates obsolete previews. Skip leaves work unconfigured without marking it successful. Existing compatible configured users go straight to Overview. A user may revisit setup from Integrations/Settings without resetting onboarding history. Measurement consent is separate and stays CLI-managed unless an independently approved core contract changes it.

### Integrations

Client selector → selected client summary → concise mechanism rows with state and adjacent action. Expand effects, prerequisites and verification locally. Provide only core-supported setup/disable/remove/recovery actions, each with its actual review policy. Show configured mechanisms separately, not one blanket green client badge implying every feature works. Disable only when genuinely unavailable, with the reason beside it.

### Pack context

Workspace selection and restrained options beside a dominant complete preview. Before workspace selection, explain the task without blocking other app destinations. Keep format, estimated budget and supported redaction behavior understandable; advanced options disclose locally. Pack owns progress/error. Completed artifact toolbar owns Copy and Export. Implementation decision: changing options discards the staged preview, preserving the existing tested invalidation behavior and preventing export under misleading current settings. Retaining separately labelled previous artifacts is deferred; it requires explicit artifact/settings ownership and export tests.

Budget failure writes/emits no new bundle and preserves existing export destinations. The staged preview is invalidated when starting a replacement pack, consistent with the draft invalidation decision above. Export validates and atomically replaces the target only after success. Show selected workspace and artifact scope. Original-format data and lexical outlines stay truthful; no TOON/AST claims. No automatic clipboard write or export. Long previews scroll inside their bounded area.

### Settings

Grouped Connection, Appearance, Report refresh and Measurement information. Connection summary and reviewed repair/install/link actions first; executable candidates/root details disclose locally. Appearance System/Light/Dark is app-local. Report refresh defaults manual; any existing timed refresh operates only under its documented app lifecycle, not an added daemon. Measurement rows expose true consent/data state and supported CLI guidance, not fake enable toggles. Do not introduce login-item behavior or updater settings without an existing/approved capability.

### Diagnostics

Selected-core context, short explanation, Run diagnostics; actual output appears after the request. Idle/running/completed/failure are explicit. Do not derive a health score or invented pass/fail checks from free-form text. Preserve selectable output. A Terminal dashboard launcher is secondary and explicitly named “Open Terminal dashboard…”; it is not the native Overview.

### Inline review and recovery

Action/client/mechanism, trusted connection, effects, affected paths and any network activity precede Apply. Fix Cancel/Apply at the bottom; scroll long effects. Cancel receives safe initial focus; Return never accidentally applies because a text field or unrelated control was focused. Escape cancels a pending review and restores focus, never rolls back a running write. Expiry replaces Apply with Regenerate review. Partial outcome describes confirmed and uncertain effects before inspection/review.

## 11. Session ownership, continuity and interaction

One app-owned setup session retains origin/return route, client, mechanism, grant draft, step, preview identity and operation identity. Navigating is not configuration success. A pending review owns the panel content: navigation controls are disabled until Cancel/completion. Programmatic navigation retains only the latest queued destination. Reviews never stack.

A running mutation cannot be duplicated. Navigating away preserves its status and a route to the eventual result; completion does not steal navigation. Restart reconstructs truth from inspection, not stored UI optimism or replaying Apply. Refresh and stale responses cannot overwrite a newer selected connection/review. Review expiry, drift and partial completion preserve the safety behavior of the core.

Shared controls specify normal, hover, pressed, selected, focused, disabled and busy states. Hover is quiet feedback, never the only way to discover an action. Buttons respond immediately on press and do not resize when labels change. Native disclosure controls expose expansion state and preserve keyboard flow. Technical values remain selectable/copyable without forcing an action.

## 12. Motion and feedback

| Interaction           | Intended behavior                                                            | Reduced-motion behavior                           |
| --------------------- | ---------------------------------------------------------------------------- | ------------------------------------------------- |
| Destination change    | Local content crossfade, 120–180 ms; latest route wins                       | Immediate change with stable focus                |
| Setup step            | Stable header/footer; short local content transition; focus new heading once | Immediate content replacement                     |
| Disclosure            | Native local expansion, approximately 180 ms where configurable, reversible  | Immediate expansion                               |
| Sheet                 | Native sheet presentation, anchored to its owner                             | System reduced-motion behavior                    |
| Press/hover/selection | Native immediate feedback; no decorative bounce                              | Same functional feedback                          |
| Long operation        | Actual progress when available, otherwise truthful indeterminate status      | Static status plus accessible busy state          |
| Refresh success/error | Update affected region, preserve values/timestamp until replacement          | Same information; no flashing or number animation |

No artificial delay to show an animation, full-page refresh fade, perpetual decorative shimmer, parallax, animated blur, counter bounce or looping success animation. Animation conveys an actual state change. Sound and haptics are not required for this desktop scope. Success is confirmed inline and remains available; failures require local next actions.

## 13. Accessibility and resilience

Native role/name/value/state for every control; appropriate headings and reading order; decorative symbols hidden from VoiceOver. Announce completion/failure once, not every progress tick. Full paths and measurement scope remain accessible even if visually truncated. Focus returns to its trigger after cancellation; keyboard scrolling reaches content above fixed footers. Tab/Shift-Tab, Return, Escape and standard window commands work without a mouse; do not assume a universal OS shortcut to reach the status item.

Test Light/Dark/System changes, Reduce Transparency, Increase Contrast, Reduce Motion, keyboard focus, VoiceOver and enlarged text. Stress fixtures: long client labels, long paths, many review effects, no workspace/core, incompatible core, unavailable reports, permissions failure, interrupted installation, changed configuration, expired preview and rapid repeated actions. Do not hide essential labels or clip actions to keep a screenshot tidy. Native file dialogs remain accessible and cancellation is harmless.

## 14. Lightweight implementation limits

Preserve an optimized baseline artifact/hash before product edits. No webview/runtime, external fonts, new icon package, hidden provider requests, animation dependency, repeated blur layer or detached worker. Prefer standard SwiftUI/AppKit controls; use availability-guarded glass only for an identified functional role. System effects do not justify bypassing resource measurements.

Three paired baseline/candidate trials on this Mac, same OS/build optimization/fixtures/appearance: settle 20 s after launch; sample 60 s at 1 s intervals with menu closed and open; use interval CPU-time deltas, not lifetime CPU averages. Run 15 manual report refreshes. Record app/core hashes, CPU, RSS, app-only bytes and refresh latency. No idle CLI child or residual operation process.

Targets: median idle CPU ≤0.5% of one core, p95 ≤2%; median RSS ≤baseline +10%; refresh p95 ≤max(baseline ×1.15, baseline +100 ms). App-only size growth >5% requires measured justification and explicit acceptance. CPU/RSS do not establish GPU/energy performance; inspect compositing/jank separately. A failing baseline does not excuse a failing candidate.

## 15. Native implementation ownership

These are proposed responsibility boundaries over existing files, not authorization to implement now. Paths below are relative to `apps/kedvio-bar/Sources/KedvioBar/`. No file deletions are planned blindly; retire duplicate routes only after their callers and lifecycle tests are reconciled.

| Existing touchpoint                                                                      | Responsibility in the reset                                                                                                     |
| ---------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| `App.swift`, `Views/MainView.swift`, `Views/MenuRootView.swift`                          | One status item, app-owned panel navigation, lazy retained Pack window                                                          |
| `Views/Components.swift`                                                                 | Shared semantic colors, reading surfaces, material roles, typography and control states; split focused helpers only when needed |
| `Services/Preferences.swift`                                                             | App-local System/Light/Dark preference; preserve existing core/consent behavior                                                 |
| `Services/AppModel.swift`, `Models/AppNavigation.swift`                                  | Shared route and setup-session continuity, review/operation ownership; avoid duplicating service state in views                 |
| `Views/FirstRunView.swift`, `Views/OnboardingView.swift`, `Views/IntegrationsView.swift` | One end-to-end setup path, selected mechanism and truthful result; reconcile existing entry points                              |
| `Views/MenuSummaryView.swift`, `Views/OverviewView.swift`                                | Shared readiness/data semantics, two useful densities, no fake dashboard history                                                |
| `Views/WorkspaceView.swift`, `Views/PlanReviewView.swift`, `Views/McpGrantView.swift`    | Complete artifact actions, native review/recovery and contextual grants                                                         |
| `Views/SettingsView.swift`, `Views/DiagnosticsView.swift`                                | Grouped preferences, local appearance, manual diagnostics and explicit terminal handoff                                         |
| Existing management/process/pack/report services                                         | Preserve their boundary; change only when a demonstrated UI contract requires it                                                |
| `Tests/KedvioBarTests/`                                                                  | Meaningful presentation, management-lifecycle, navigation and artifact-preservation checks; actual UI acceptance is additional  |

Independent review focus: stale review after a core change; navigation during Apply; oversized effects/paths at minimum size; off/no-data/zero confusion; relaunch/sleep/wake leaving duplicate icons or processes. Each needs native evidence or a targeted state/lifecycle test, not a screenshot alone.

## 16. One implementation and acceptance sequence

All work remains in PR #31 with several coherent code commits, not additional planning-only PRs. Existing inline execution preference is retained.

1. **Freeze this native design.** User reviews this single document and its reference comparison. No more HTML/mock app work. Decisions below are proposed until that review.
2. **Implement the shared native foundation and whole experience.** Update app window ownership, tokens/material roles, navigation, shared state components and setup-session continuity; compose every destination against this contract. Retain the core boundary, receipts/backups/review safety and single-instance behavior. Review proposed file boundaries before edits; do not blindly copy the discarded prototype or remove product files outside an explicit implementation change.
3. **Verify behavior and native rendering together.** Extend meaningful model/integration tests for session routing, review expiry/cancellation, duplicate apply, partial outcomes and preserved artifacts. Build an optimized app and matching core. Clean-install into fresh test prefix/state on this Mac; compare relevant CLI behavior with the checksum-verified published stable artifact. Normal user profiles remain untouched.
4. **Perform one full native acceptance matrix, then one prioritized correction batch.** Fix blockers and recheck affected cases on the final artifact. Every visible screen, menu and sheet must be inspected, not merely compiled. No unrequested style change during implementation. If a native constraint requires deviation, record its reason and replacement decision here before treating it as accepted.
5. **Deliver evidence and retain draft status.** App/core hashes and provenance, true state fixtures, screenshots at matched content points and backing scale, interaction results, resource comparison and remaining gates. User satisfaction remains the merge gate; no release is implied.

| Acceptance group                                | Required native evidence                                                                                                                                       |
| ----------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A1–A3 setup / existing user / client mechanisms | No-core path through verified setup; trusted configured short path; every supported client/mechanism; separate consent and observed activity                   |
| A4–A5 continuity / menu                         | Back/Skip/replay; navigation during review and operation; one icon/window; all five client routes and menu footer reachability                                 |
| A6–A7 data / recovery                           | Off, unavailable, no data, zero, partial and stale; expired/cancelled/partial write; no false green status                                                     |
| A8–A9 pack / settings / diagnostics             | Real complete artifact, low budget, destination failure; local appearance preference; manual diagnostic output; harmless cancellation                          |
| A10 geometry / chrome                           | 820 × 600, 1040 × 700 and larger; titlebar/traffic lights, long paths/effects, constrained menu, multiple displays/anchor; no white patches or clipped actions |
| A11 materials / appearance                      | Light/dark; bright/dark/saturated/busy backdrops; active/inactive window; reduced transparency/high contrast/motion; composed contrast checks                  |
| A12 input / accessibility                       | Keyboard, VoiceOver, focus ownership/restoration, enlarged text, interruptions and rapid repeated input                                                        |

Record Pass, Fail or Unverified with disposition. Source renders, HTML, token contrast arithmetic and tests are supporting evidence, not substitutes for final native acceptance. macOS 14 target compilation does not establish macOS 14 runtime qualification; an unavailable minimum-OS test stays explicitly unverified for release qualification.

## 17. Coverage check and current verdict

| Design question                                                     | Decision location                                              |
| ------------------------------------------------------------------- | -------------------------------------------------------------- |
| What makes Kedvio useful and distinct?                              | Intent, reference comparison, truth model and screen contracts |
| Colors, light/dark/system, selection and failure?                   | Section 5                                                      |
| Exactly where is it translucent, and what happens on older systems? | Section 6                                                      |
| Fonts, icons, identity, dimensions, spacing, corners and resizing?  | Section 7                                                      |
| Menu, window, first run, all destinations and action placement?     | Sections 8–10                                                  |
| State transitions, review ownership, motion and feedback?           | Sections 9, 11–12                                              |
| Accessibility, exceptional inputs and lightweight behavior?         | Sections 13–14                                                 |
| How do we know the shipped native app matches the decisions?        | Section 16                                                     |

**Verdict:** this contract is sufficiently specific to judge a complete native implementation. It does not establish that the current app is polished, or that the new design has passed usability acceptance. Competitor patterns support the selected approach; the actual app, task completion and native acceptance determine whether it succeeds.

Earlier five-agent findings remain relevant input below. They reviewed the earlier plan, not this replacement; do not describe this proposal as newly approved by five agents.

## Five-agent review and reconciled decisions (2026-11-06)

Five independent reviewers challenged the original plan without editing product code: product UX, visual/layout, native architecture, accessibility, and delivery/performance. They found substantive gaps; this is a revision of the plan, not five votes that the existing UI is good.

| Reviewer             | Main gap accepted                                                                        | Decision now pinned                                                                                                  |
| -------------------- | ---------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| Product UX           | Vague next action, optional workspace presented as foundational, incomplete setup result | Explicit recovery/readiness priority; optional Pack context tool; mechanism-specific verified result and next use    |
| Visual/layout        | No actual composition/token/material/transition contract; HTML/native mismatch risk      | Ground-up composition, labeled Mac sidebar, point-based constraints, role-based materials and early native specimens |
| Native architecture  | View-owned setup state, duplicate scene routes, mechanism deep-link promise unsupported  | Window-owned setup session; one retained owner; client-summary routes; tested operation/core machinery retained      |
| Accessibility        | Generic focus/VoiceOver/fallback assertions without journeys or outcomes                 | Concrete input, announcement, safety, adaptive-layout and native-setting acceptance contracts                        |
| Delivery/performance | Unlimited state combinations, multi-build evidence, unmeasured lightweight claim         | Finite A1–A12 matrix, fresh/stable comparison, one final artifact set, fixed resource protocol and stop rule         |

Historical review resolution (superseded by the approved menu-first reference revision above): use a 176-point horizontal labeled sidebar rather than preserving the current vertical icon rail; make packing a secondary tool rather than equal primary navigation. Recover partial/drifted existing work before adding an integration. These are proposed design decisions for the complete package, not claims of prior user approval.

Skills applied across the review: posture-core, ui-ux-pro-max, apple-design, frontend-design, posture-testing, requesting-code-review, writing-plans and dispatching-parallel-agents. Skill discovery checked the directory and CLI search, then inspected [AvdLee’s SwiftUI Expert skill](https://github.com/AvdLee/SwiftUI-Agent-Skill) and its macOS scene/window references. Use its state ownership, view invalidation, availability and native-host guidance selectively; validate platform API details with current Apple documentation at implementation time. No extra skill, dependency or framework was installed, and skill popularity is not evidence of design correctness.

If a blocking defect survives the correction batch, report its exact reproduction and fix only that defect, then rerun affected evidence. Do not restart style research or reopen completed screens. Stop when the named gates pass and the user accepts the complete native experience. A new user-requested visual direction is an explicit scope revision.

### Approved visual direction correction — November 9, 2026

The earlier mint palette was retained without adequate comparison. The approved correction separates indigo actions, neutral selection and green success; it keeps opaque graphite/white reading surfaces and subdued navigation material. Overview removes the readiness container and combines measurements into one group, so readiness leads without competing with several equally weighted cards. These are Kedvio design choices, not Apple-prescribed colors. Existing review, consent and configuration boundaries remain in place.
