# Kedvio native UI refinement proposal

Status: the 2026-11-03 reference was approved for implementation, but the user rejected its native presentation on 2026-11-04. After live Headroom inspection, the user approved a further inline refinement: a native behind-window shell, 96-point labeled navigation rail, layered reading groups and skippable first-run flow. Final user visual acceptance remains open. This proposal changes presentation and interaction detail over existing flows, not the Rust/app boundary or committed feature scope. The user has authorized implementation in the existing PR #31.

The earlier [visual review pack](visual-review/index.html) is retained as a historical reference; the current refinement is shown in [source-rendered previews](../../evaluations/mac-companion/previews/refinement/settings-dark-sample.png). It is a standalone, CSS-only design artifact: no JavaScript, package manifest, external fonts, network calls or real actions. It is not the installed app or evidence of native acceptance. Its external screen/state controls are review aids, not proposed app preferences.

## Intent and trade-offs

Make a coherent, calm Mac utility that feels deliberately designed in both appearances. “2027 ready” means clear hierarchy, accessible controls, truthful states, dependable navigation and efficient rendering. It does not require novelty effects or continuous motion. Preserve the chosen mint/material direction while replacing arbitrary sizing and default component combinations with a consistent system.

Choose a useful menu panel plus a detail window. A compact panel serves quick checks and shortcuts; the window serves configuration review, diagnostics and packing. The cost is designing two densities from shared data and components. Avoid shrinking the whole dashboard into the menu or forcing a dashboard launch for every action.

## Audit of the current candidate

The existing native test app was inspected directly. These are observed design deficiencies, not new security findings:

| Problem                                                                                | Required correction                                                                                  |
| -------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| Settings surrounds even a collapsed disclosure with a large card                       | Use compact, grouped setting rows; retain space for explanations only where needed                   |
| Client expansion produces a long nested stack of repeated status labels and paragraphs | Give each mechanism a concise row with its own action and one explicit explanation/recovery location |
| “Review connect mcp…” exposes a mechanically generated action label                    | Use “Review connection…” after an access editor, with “Workspace tools · MCP” as the feature label   |
| Mint selection, symbols and materials vary across surfaces                             | Define shared semantic tokens and component states before changing views                             |
| The menu previously collapsed despite a populated accessibility tree                   | Measure actual window fitting and inspect the visible popover, not only model state                  |
| Sample-data previews look unlike real empty states                                     | Design no-data, consent-off, disconnected and failure presentations explicitly                       |
| Model/service passes were treated as visual readiness                                  | Require comparison of final native screenshots and interaction checks against the accepted design    |

## Research and confidence

This focused review builds on the [14-repository comparison](../../evaluations/mac-companion/competitive-review.md). It uses published UI/screens and official workflow documentation, not a claim of hands-on qualification of competitor installations.

| Reference                                                                                                                                                                                                                                               | Evidence used                                                                                  | Kedvio decision                                                                                                                 |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| [Apple materials](https://developer.apple.com/design/human-interface-guidelines/materials) and [Liquid Glass](https://www.apple.com/newsroom/2025/06/apple-introduces-a-delightful-and-elegant-new-software-design/)                                    | Content/chrome separation and native material direction                                        | Reserve material for navigation/chrome; keep reading surfaces stable and opaque; support reduced transparency                   |
| [CodexBar UI](https://github.com/steipete/CodexBar/blob/main/docs/ui.md) and [refresh behavior](https://github.com/steipete/CodexBar/blob/main/docs/refresh-loop.md)                                                                                    | Menu/settings composition, consistent state projections, manual refresh and stale presentation | Share presentation rules; keep last good values with freshness; retain Kedvio's manual default and local aggregate boundary     |
| [CC Switch interface](https://github.com/farion1231/cc-switch/blob/main/docs/user-manual/en/1-getting-started/1.3-interface.md) and [settings](https://github.com/farion1231/cc-switch/blob/main/docs/user-manual/en/1-getting-started/1.5-settings.md) | Client/global navigation, grouped preferences, contextual actions                              | Separate client configuration from app preferences; put actions beside their mechanism; do not adopt its provider/routing scope |
| [ExtraHeadroom Desktop](https://github.com/gglucass/headroom-desktop) and [published product](https://extraheadroom.com/)                                                                                                                               | Results hierarchy, setup-effect disclosure and published dashboard/add-on screens              | Explain what changed and what follows; do not import proxy controls, unsupported timelines or causal savings claims             |
| [Raycast changelog](https://www.raycast.com/changelog)                                                                                                                                                                                                  | Published attention to focus order, sticky table context and progressive detail                | Treat keyboard behavior, scrolling and resource use as part of polish, without importing its feature set                        |

The generic design-system search returned web landing-page patterns and unrelated font/palette choices; these were rejected. Targeted skill guidance informed consistent typography and navigation. Platform-specific decisions follow native design references and the existing SwiftUI/AppKit stack. Research does not certify performance, accuracy or current native compatibility of another product.

## Canonical visual system

All dimensions below are points for the eventual native implementation. The HTML uses CSS pixels only as a review approximation. Keep system typography and SF Symbols; the prototype's generic vector/text glyphs are placeholders for a consistent native symbol treatment, not new brand assets.

| Token          | Proposal                                                                                                                               |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| Main window    | Default 1040 × 700 including native chrome; qualify at 820 × 600 and a larger window                                                   |
| Sidebar        | 96 wide; labeled icon destinations 76 × 64, 8-point gaps; Diagnostics/Settings anchored below                                          |
| Content rhythm | 32 horizontal, 28 top; section separation 22–24; row padding 14–16; local gaps 6/8/12                                                  |
| Type           | Page title 26 bold; section 14/20 semibold; body/control 13; secondary 12; metadata 11; no essential action conveyed only in tiny text |
| Numbers        | Main estimate 40–43, menu estimate 29; tabular numerals; compact display retains access to full value                                  |
| Shapes         | Window uses native corners; grouped surfaces radius 18; controls 10–12; avoid a separate oversized card for each disclosure            |
| Light          | Ink `#202127`, secondary `#62646C`, canvas `#F5F5F7`, surface white, sidebar `#EEEEF2`, selection `#E2EEE9`, action `#176B50`          |
| Dark           | Ink `#F4F4F6`, secondary `#B0B1BA`, canvas `#111215`, surface `#1D1E23`, sidebar `#191A1F`, selection `#263B34`, action text `#A7E6CB` |
| Status         | Neutral setup state, subdued green configured state, amber needs-review/partial state; always include text/symbol evidence             |
| Coverage       | Static, bounded, labeled bars only for known shares; no indeterminate animation or quota implication                                   |
| Motion         | Only response to an action; approximately 120–180 ms opacity/selection feedback; no idle loops, parallax or animated counters          |

Essential text must meet 4.5:1; focus/required control boundaries must remain distinct. Earlier palette contrast calculations do not qualify the revised tokens or native material. Reduced transparency uses opaque backgrounds; increased contrast strengthens necessary boundaries. Dark appearance uses its own palette, not inversion. macOS 26+ supplies native glass for the menu Pack control, with regular-material fallback on earlier systems. The menu now uses one continuous system popover backdrop; its header has no separate material strip. Main-window content extends under the transparent title bar. Reading groups use a shared tinted fill, not additional blur passes.

## Surfaces and placements

| Surface       | Layout and primary behavior                                                                                                                                                                                                                                                                                                                                                                                                                           |
| ------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Overview      | Two balanced result sections; grouped integration rows; compact latest operation/recovery entry; modest pack shortcut. Installation paths belong in Settings. No empty progress meters or giant setup banner above useful results                                                                                                                                                                                                                     |
| Menu          | Width 360, default preferred height 500, constrained to visible screen space. Fixed identity/refresh header and action footer; only middle scrolls. Results and per-source cache share appear directly; no-data and CLI-not-selected have their own composition. Primary clients first; additional clients remain in More clients. Pack workspace is available with a selected CLI, independently of measurement consent. Show dashboard is secondary |
| Integrations  | One client selection level, then concise mechanisms for that client. The visual tabs represent client selection, not a second global navigation hierarchy. A client's grants and unfinished editor stay isolated. Existing backend-supported actions remain accessible; no automatic setup or silent toggles                                                                                                                                          |
| Access editor | Folder grants next to the relevant MCP mechanism; selected paths, remove/change controls and an advanced artifact-grant disclosure. Review connection prepares a plan rather than applying it                                                                                                                                                                                                                                                         |
| Review sheet  | Focused sheet over the detail window; action/client, selected CLI/root, every affected path and network effect. Paths wrap/select without truncation. Fixed Cancel/Apply area; long effect lists scroll. The sample No network label must be replaced by the real plan's network effects                                                                                                                                                              |
| Workspace     | Source/options pane beside a larger preview. Visible format/budget labels; one Pack action. Copy and Export belong to the artifact toolbar; Discard is secondary. Preview scrolling is contained; exported content remains complete                                                                                                                                                                                                                   |
| Settings      | Use a maximum reading width of 800. Group Installation, Refresh and independent Measurement states into compact icon-led rows. Measurement On/Off labels are statuses, not consent switches. Compact advanced connection disclosure; no giant empty card. Consent remains CLI-managed; do not add a functional enable switch without an approved shared-core operation                                                                                |
| Diagnostics   | Manual Run action and selected-core context; render the supplied summary honestly. A separate terminal-dashboard action explains its destination. Do not invent structured check statuses from an unstructured string                                                                                                                                                                                                                                 |

Keep the main reading width controlled on wide windows. At minimum width, wrap secondary descriptions and move row actions below labels before clipping. Collapse paired metric/workspace columns when necessary; do not add horizontal scrolling to settings or the entire app. A bounded source-code preview may scroll horizontally. Large effect sets and long paths must not push sheet actions offscreen.

## State contract

| State                   | Required presentation and behavior                                                                                                   |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| No selected CLI         | One setup action and an advanced selection route; no fake available/active status; workspace selection is not required for setup     |
| Measurement off         | Explain that configured tools still work. Keep retained historical results when the core supplies them; Off is not zero or deletion  |
| Known zero              | Show 0 only when the relevant source provides a known zero; keep its coverage/consent context                                        |
| Unavailable/unknown     | Use unavailable text or an em dash with explanation; no empty 0% bar and no implication that setup is broken                         |
| Loading/refresh         | Keep last good data and original timestamp; one bounded progress indication beside the initiating action; prevent duplicate requests |
| Stale                   | One concise warning with Refresh/recovery path; retain last good values and mark their age, rather than replacing them with zero     |
| Partial coverage        | Show share only with its source/denominator caveat; keep counts and coverage details discoverable; not a complete efficiency verdict |
| Drifted configuration   | Needs review beside the affected mechanism; explain what can be inspected before retry; no automatic overwrite                       |
| Plan expired/changed    | Disable the old Apply action and offer a new review; retain actionable error text near the sheet action area                         |
| Apply in progress       | Prevent a second mutation; show Request cancellation only while supported. Cancellation is a request, not undo                       |
| Partial/failed mutation | Retain operation ID, committed steps, message and recovery independently of follow-up inspection success                             |
| Pack/export failure     | Error beside the relevant workflow, with retry/correction; preserve the existing destination and accurate commit/cancel outcome      |
| Preview truncated       | Explicit first-64-KiB notice; Copy/Export use the complete artifact; the preview never silently represents itself as complete        |

The artifact demonstrates representative combinations, not a complete state machine. Its external preview toggles are meaningful only on relevant surfaces. Implementation fixtures must exercise the full matrix above, including populated results with measurement later disabled, long paths and large effect lists.

## Lightweight implementation boundary

Keep SwiftUI/AppKit/Foundation and the independent Rust core. Use `NSVisualEffectView` with behind-window blending as the shared backdrop, with opaque fallbacks for reduced transparency and increased contrast. No web view, third-party UI runtime, remote font, new server/proxy, provider polling or decorative background work. The CSS-only artifact is a disposable design reference, not a proposal to ship HTML. Reuse shared components and presentation rules, rather than parallel app/menu logic.

Manual mode retains no periodic report timer. Optional auto-refresh keeps the existing bounded, tolerant, sleep-aware behavior. Open one primary window; preserve jobs/previews across navigation and durable CLI behavior after app removal. The separate-repository evaluation stays deferred.

Measure against the current candidate using the same core, synthetic state, appearance and workload: bundle bytes excluding development artifacts, settled app/menu RSS, per-process idle CPU, refresh duration and residual children. Proposed regression budgets are no new runtime dependencies, no hidden manual-mode polling and no unexplained increase above 10% in settled median RSS or 5% in the app-only bundle. These are review targets, not measured claims; sustained energy/GPU behavior still needs its own evidence.

## Acceptance before implementation is called complete

1. The user authorized implementation of the original reference and then requested this refinement directly on 2026-11-04; no additional planning-only approval is required. Final visual satisfaction remains a separate acceptance gate.
2. Implement the shared tokens/components first, then Overview and menu together. Compare actual native output at the same size, appearance and fixture as the accepted proposal before proceeding to remaining surfaces.
3. Complete Integrations/review, Workspace, Settings and Diagnostics in this same PR. Preserve existing machine contracts and all advertised actions; do not create a planning-only PR per screen.
4. Compare real native screenshots in light and dark at default/minimum/larger sizes. Check title, sidebar, row heights, action positions, long content and scroll ownership. Platform chrome/material may differ; accidental layout drift is a defect.
5. Exercise keyboard focus/shortcuts, Escape, VoiceOver names/order, selected state, reduced transparency/motion, increased contrast and click targets. Opening a review must not change configuration; the final action must identify what it applies.
6. Run actual-view menu fitting tests, model/service and Rust gates. Treat those as complementary to visual/interaction acceptance, never a replacement. Reproduce the previously collapsed menu and verify the visible panel and anchored actions.
7. Clean-install a matching CLI/app into isolated state on this Mac, measure footprint and record exact artifacts and unperformed gates. Keep PR #31 draft until user satisfaction. No version, CHANGELOG, release or repository migration is authorized here.

## Refinement rationale

The November 4 screenshots showed an almost uniform green surface, oversized settings rows, repetitive menu explanations and heavy status pills. The revision separates neutral canvas from raised content, reserves mint for selection/status, uses progressive disclosure for installation detail, and presents setup actions beside compact client rows. Current [Apple iOS design](https://www.apple.com/os/ios/), [SwiftUI glass documentation](<https://developer.apple.com/documentation/swiftui/view/glasseffect(_:in:)>) and [Headroom](https://headroom.bar/) informed the focused review alongside the sources above. These references inform composition, not claims of feature parity or native qualification.

## Implemented evidence

The [November 4 acceptance record](../../evaluations/mac-companion/native-acceptance.md#neutral-surface-refinement-2026-11-04) and [refinement receipt](../../evaluations/mac-companion/refinement-validation.json) describe the current build. Earlier `polish-validation.json` and previews remain historical evidence. Source renders and live interaction observations remain distinct; resource and accessibility qualification limits are explicit. PR #31 remains draft.

## Approved live-reference implementation increment

The user approved the five-step direction after the installed Headroom 0.9.55 review on November 4. The inspection covered Home, Optimize, Activity, Addons, Settings, setup explanations, disclosures and history switching; installer onboarding came from user screenshots. No connector, learning, privacy, installation or account setting was changed. Exact animation timing and a fresh Headroom onboarding session were not measured. The skill’s generic design-system search returned website hero patterns, which were rejected; targeted onboarding/reduced-motion guidance informed the native implementation.

The first-run flow is local presentation state, not a new core subsystem. Welcome explains purpose; Your core recognizes an inspected selection or offers the existing reviewed installer/trusted-candidate selection; Your tools chooses an optional destination; Ready opens Overview or the selected client’s existing controls. It does not install tools or change measurement merely by advancing. Skip, Back, sidebar navigation and Settings replay remain available. Native controls retain keyboard semantics, action feedback respects reduced motion, and no idle animation/timer was added.
