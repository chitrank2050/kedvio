# Changelog

All notable changes to Kedvio will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).


---

## [0.2.0] - 2026-10-03
[Full Changelog](https://github.com/chitrank2050/kedvio/compare/v0.1.0...v0.2.0)


### Features

- V2 ongoing metrics ([#4](https://github.com/chitrank2050/kedvio/pull/4)) ([c722798](https://github.com/chitrank2050/kedvio/commit/c7227989ab9c8d55dc577864cc5426ea22735db2))
- Add versioned local metrics ledger ([93b3db9](https://github.com/chitrank2050/kedvio/commit/93b3db950a65aef1fcce6baf40db1e56012f25b1))
- Make metrics recording concurrent and fail open ([768e7c4](https://github.com/chitrank2050/kedvio/commit/768e7c4078ec151419f86bbed4ebec2a96bf9b13))
- Add offline savings report ([6bc4406](https://github.com/chitrank2050/kedvio/commit/6bc440668268c8f8025ec01db203e38c3d7aa3ae))
- Add safe hook accounting metadata ([77d5de6](https://github.com/chitrank2050/kedvio/commit/77d5de6db6fe3bdd7c0855bda3e7d6ae337ae584))
- Add fail open metrics recording command ([8db668e](https://github.com/chitrank2050/kedvio/commit/8db668e3b4b1f75b786603e6148c7cc3e1e591ff))
- Record hook savings fail open ([f974684](https://github.com/chitrank2050/kedvio/commit/f974684150ba7500e1cc3714f0ab47f22c03c240))
- Add savings tool and category filters ([630e1f0](https://github.com/chitrank2050/kedvio/commit/630e1f09773d04d51b69f4a991266f73fcab72f6))
- Bound local metrics retention ([05fc197](https://github.com/chitrank2050/kedvio/commit/05fc197c4dbe33b8fecbbfe3d2d40f691975d6a1))
- Add interactive multi-select client picker for setup command ([d423263](https://github.com/chitrank2050/kedvio/commit/d4232639a6fa22c8838aca542a70167835b43852))
- Gate local metrics on explicit consent ([ecfcfc9](https://github.com/chitrank2050/kedvio/commit/ecfcfc99037d4b53f7a917c7f5bb7809ae90184c))
- Add local metrics consent controls ([b591db4](https://github.com/chitrank2050/kedvio/commit/b591db4a6ee32776242f962632991961c65ac76f))
- Normalize metrics timestamps and add pruning ([1ecc624](https://github.com/chitrank2050/kedvio/commit/1ecc6240f335f97c562a83c0d06fe95d38f7d4fb))
- Record opted-in conversion failures ([8f29766](https://github.com/chitrank2050/kedvio/commit/8f2976636084714ead1d4a376bc9024dfe485257))
- Reuse release candidate artifacts during recovery ([964e654](https://github.com/chitrank2050/kedvio/commit/964e654f9e0a326fc01ad687fa4b0d7a725173f0))
- Record metrics recorder failures ([5a42faf](https://github.com/chitrank2050/kedvio/commit/5a42faf1b649a044c63849efef985b7ae237f347))
- Add opt-in RTK savings summary ([e3ea143](https://github.com/chitrank2050/kedvio/commit/e3ea1432bcd836628602f4834776c69dd8e17930))
- Add opt-in local benchmark command ([333d39c](https://github.com/chitrank2050/kedvio/commit/333d39c2ffdffa53aa3a2839538856e7f89f4990))
- **benchmark:** Measure offline shell output folding ([646a7ac](https://github.com/chitrank2050/kedvio/commit/646a7ac770bd762966bb48ecc9cf1f995648bf77))
- **optimizer:** Add opt-in Claude Bash output adapter ([36af8ac](https://github.com/chitrank2050/kedvio/commit/36af8acb7285ad1129d63c70f152986cb40e15bf))
- **instructions:** Harden managed instructions with local model token economy rules ([8dc9911](https://github.com/chitrank2050/kedvio/commit/8dc99115789cfb552c60add39429f29d294bfaa1))
- **optimizer:** Add native opencode optimizer plugin adapter and lifecycle management ([04b6eb8](https://github.com/chitrank2050/kedvio/commit/04b6eb8233b97db6df6cf4b49cb20f8fbdf2caea))
- **metrics:** Capture RTK hook byte counts and add savings ratio percentage ([08c2643](https://github.com/chitrank2050/kedvio/commit/08c264310bc2802a7b33e00f249a22687a136719))
- **cli:** Add mcp enable, disable, and list commands for dynamic addon management ([c3a1a03](https://github.com/chitrank2050/kedvio/commit/c3a1a03f38850b8f2239a1e6f4bedad622c1559c))
- Add --purge option to uninstall command and create standalone uninstaller script ([40ad45b](https://github.com/chitrank2050/kedvio/commit/40ad45be5a034730dceef807e459557bdc7c7d80))
- **savings:** Add API-equivalent dollar savings estimation with configurable pricing ([f05a59b](https://github.com/chitrank2050/kedvio/commit/f05a59b32141ceb1ad12f6bd92d631c938cdb324))
- **health:** Add metrics ledger and optimizer self-healing diagnostics to doctor and repair ([f28d6c2](https://github.com/chitrank2050/kedvio/commit/f28d6c263eb48b30814cb398824686f933892a4c))
- **release:** Add local release candidate build packaging harness and test suite ([d6da7b2](https://github.com/chitrank2050/kedvio/commit/d6da7b21ba7c9e5dfa981e96f2e3b84a24c5d13c))
- **state:** Implement content-addressed local artifact store for reversible breadcrumbs ([dbc0bbb](https://github.com/chitrank2050/kedvio/commit/dbc0bbb28f361e6d3e380978417660e6c9b7da1b))
- **optimizer:** Persist raw tool output to artifact store and emit retrieval breadcrumbs ([b1dac6d](https://github.com/chitrank2050/kedvio/commit/b1dac6d5ee62161c79dad5d0f1df9d9c9bb95330))
- **cli:** Add kedvio expand and artifacts commands for retrieving compressed outputs ([802e487](https://github.com/chitrank2050/kedvio/commit/802e4871beb5d883c4148443ae9c1d4a63394d2a))
- **health:** Wire artifact store retention diagnostics and pruning into doctor and repair ([039c593](https://github.com/chitrank2050/kedvio/commit/039c593c832c454cef072c70c1170261922e47e3))
- **config:** Enforce canonical alphabetical sorting for JSON and TOML client configurations ([ac421ef](https://github.com/chitrank2050/kedvio/commit/ac421ef9b90a629e342553b80a443d8239515434))
- **clients:** Enforce deterministic instruction sequencing and in-place updates ([862e659](https://github.com/chitrank2050/kedvio/commit/862e6591cc1593ac174cd27af5a0f6b97724797d))
- **health:** Add prompt cache alignment diagnosis and repair to doctor and repair ([da25768](https://github.com/chitrank2050/kedvio/commit/da257686057026f962acdbeccca6b44c4c4e78ff))
- **schema:** Implement mcp tool schema minification engine ([4220192](https://github.com/chitrank2050/kedvio/commit/42201923683875b79ff35f832f90cdf7ee777936))
- **cli:** Add mcp compact and uncompact commands and setup compact flag ([ad38a8c](https://github.com/chitrank2050/kedvio/commit/ad38a8c437b0e4434da05d5eaa01928b81d5ab89))
- **optimizer:** Add toon-style tabular output compacting to transient hooks ([32d64fa](https://github.com/chitrank2050/kedvio/commit/32d64fa8e556076c12e5a42b7dcca4484694c08d))
- **metrics:** Track schema minification and toon compaction savings ([db5ad1f](https://github.com/chitrank2050/kedvio/commit/db5ad1f31aaeae4fc6d91943c765b2114be00127))
- **learn:** Add adaptive failure learning command and rule synthesis ([960d2f5](https://github.com/chitrank2050/kedvio/commit/960d2f5eda3410eac3cd79545bef7976b835c51e))
- **outline:** Add ast-aware symbol outline mode for agents ([93af313](https://github.com/chitrank2050/kedvio/commit/93af3139d33f85a65d44aa3938ea821da55b50fe))
- **dashboard:** Add zero-daemon interactive terminal telemetry tui ([1c25e75](https://github.com/chitrank2050/kedvio/commit/1c25e7569c9aa06419f4dab9dbe0fd4f8ab4a2ff))
- Updated dashboard state to include tools and rtk ([6a6fa8e](https://github.com/chitrank2050/kedvio/commit/6a6fa8e06eec7cc2c246499fc1d7a363c78f239c))
- Add Codex support to output optimizer command ([ca516d9](https://github.com/chitrank2050/kedvio/commit/ca516d9f0a3eb066a9c7cf7ebdcded3604d6e895))
- Add dashboard metrics reset functionality with confirmation modal and flash notifications ([91f39c4](https://github.com/chitrank2050/kedvio/commit/91f39c4cadff05969c876b4ba762457a84b58a49))
- Add --all flag to metrics reset command and dashboard to clear external RTK token statistics ([5b5a605](https://github.com/chitrank2050/kedvio/commit/5b5a6054aff799b9b6d59356e8b77abad54aebf3))
- Add native Codex support for RTK instruction setup and removal ([ffb9fa3](https://github.com/chitrank2050/kedvio/commit/ffb9fa37863dd3a89c18f506a8eae809dde045e0))
- Add metrics fallback for unwritable paths and codex client environment detection ([54453d8](https://github.com/chitrank2050/kedvio/commit/54453d8e7d8e15745c271b5547af29d8f28200ae))
- Add fallback RTK database in /tmp with automatic merging and cleanup ([711bee0](https://github.com/chitrank2050/kedvio/commit/711bee0f601d3fcdd946a016d7db50708950119a))
- Add RTK aggregate summary row to dashboard table and update savings calculations ([a8e3ff0](https://github.com/chitrank2050/kedvio/commit/a8e3ff0e7731d00f0e28654a516dde01541b665e))
- Load and integrate recent RTK command events into dashboard state and UI ([aa6cbd3](https://github.com/chitrank2050/kedvio/commit/aa6cbd3bb3894883a4bd66d1af573ab6d8d350ee))
- Add rtk wrapper script deployment, configuration tuning, and codex integration syncing ([aff4299](https://github.com/chitrank2050/kedvio/commit/aff429972d50f819f47a210b626b776dfb201983))


### Bug Fixes

- Allow changelog pull request metadata ([1170194](https://github.com/chitrank2050/kedvio/commit/11701946a826e881d66d04f8b9146e06cddbf4a7))
- Publish generated release notes ([7979252](https://github.com/chitrank2050/kedvio/commit/7979252395e4dd8e328d85ba8058116df0c40c12))
- Allow portable job checkout ([5b90462](https://github.com/chitrank2050/kedvio/commit/5b904627d8b7e167048af39295beaae04c967835))
- Make hook metrics explicitly optional ([71382e1](https://github.com/chitrank2050/kedvio/commit/71382e15540fdfce24bb1c033333aad6d6f7f9a1))
- Make markitdown cache keys portable ([166be2b](https://github.com/chitrank2050/kedvio/commit/166be2bbd53367d01dfad1ecbba04059569c44e7))
- Serialize metrics ledger lifecycle mutations ([561abe6](https://github.com/chitrank2050/kedvio/commit/561abe637b92d080f2375d9604039be614e6fb68))
- Bound metrics ledger input sizes ([915c87d](https://github.com/chitrank2050/kedvio/commit/915c87dbcc26794d1d1b35290ad3711dccdaf0f4))
- Accept already-enabled Claude Ponytail plugin ([85918a9](https://github.com/chitrank2050/kedvio/commit/85918a989ee62f6b41ab51db7566bd90e5b31205))
- Distinguish unavailable token measurements ([2450553](https://github.com/chitrank2050/kedvio/commit/2450553690ac219abc8cdd1ddfd7bd289029283c))
- Report metrics ledger availability ([eec564f](https://github.com/chitrank2050/kedvio/commit/eec564f6c4c7e462cd0bd16d5dc34854da26aa6b))
- Validate metrics producer metadata ([25eb28e](https://github.com/chitrank2050/kedvio/commit/25eb28eeb6914ac211ac597db12758a1a7f702e0))
- Bound opt-in hook metrics recording ([87d4309](https://github.com/chitrank2050/kedvio/commit/87d4309dc5e38023324b46b5415b11860f2c3626))
- Bind releases to the requested tag commit ([d4da304](https://github.com/chitrank2050/kedvio/commit/d4da304aa985a69c397f5d54013e8284fe0010d2))
- Verify and complete release assets safely ([1ed5695](https://github.com/chitrank2050/kedvio/commit/1ed5695bc3f7dd5e9124a33a1b29cb9552d420a9))
- Terminate RTK descendants on timeout ([c67acbd](https://github.com/chitrank2050/kedvio/commit/c67acbd83eb58c465a0ffa0146975ed4bfadb0cf))
- Bind release recovery to workflow identity ([9099c55](https://github.com/chitrank2050/kedvio/commit/9099c5502af64bc2456bcabe6d37649533e8503a))
- Verify recovered release attestations ([b9d91e5](https://github.com/chitrank2050/kedvio/commit/b9d91e5ada63de8fad234656eb5211618cf214de))
- **optimizer:** Use standard async function signature for opencode output plugin ([3b59c55](https://github.com/chitrank2050/kedvio/commit/3b59c550c4f50ebe301ed88993f0c1585ca2b7ac))
- **cli:** Support agent subshell path exports and fix client integration contexts ([ef0c55d](https://github.com/chitrank2050/kedvio/commit/ef0c55d30a3ac3088bb4bb30a03141d1ba82c247))
- **metrics:** Prevent interactive prompt hang during test execution ([b9633e1](https://github.com/chitrank2050/kedvio/commit/b9633e1764a022615f79930f319a6d4737221e93))
- Restrict lock file permissions and remove duplicate UTF-8 check ([17f7fd8](https://github.com/chitrank2050/kedvio/commit/17f7fd8204793bd062862a11a193d6f787e6e864))
- Include --all flag in rtk gain and kill process group on Unix ([8d78378](https://github.com/chitrank2050/kedvio/commit/8d78378b55a21825183cb93d1fb027804f8172d2))
- Use second managed file for settings path in doctor ([d829192](https://github.com/chitrank2050/kedvio/commit/d82919256e3216a74fdd8dc84d6a0c3a532866aa))


### Performance

- Measure and trim MarkItDown fast path ([ef5ee28](https://github.com/chitrank2050/kedvio/commit/ef5ee28ceac21a22b9b90c36a30a274c27064456))
- Verify MarkItDown hook overhead ([8bf1b28](https://github.com/chitrank2050/kedvio/commit/8bf1b28b2fb4f4889aaf00d68cc7c834359e67f8))
- **benchmark:** Measure optimizer handler overhead ([022eaea](https://github.com/chitrank2050/kedvio/commit/022eaeabedd1ddf0771c9f07583e38856a089cb3))
- **benchmark:** Measure spawned optimizer hook process invocation overhead ([26e42ce](https://github.com/chitrank2050/kedvio/commit/26e42ce9f431d6035799edf943687660006b4e86))
- **serena:** Use claude-code profile for opencode to prune redundant tools ([eb82be8](https://github.com/chitrank2050/kedvio/commit/eb82be8cf9c7838da6bae0fc54c24e73cedb2b50))
- **metrics:** Migrate local ledger to append-only JSONL format ([bef7949](https://github.com/chitrank2050/kedvio/commit/bef794903f2d6f2ee8c6da7ad581aef95af46be0))


<details>
<summary>Internal changes</summary>


### Refactoring

- Remove cmd-length metric recording from RTK hooks & mark unverified savings as unavailable ([25a3475](https://github.com/chitrank2050/kedvio/commit/25a34759b0cc134fdafdbe0d79bb4e5d70d05738))
- **clients:** Scope adapters, detection, and lifecycle commands to CLI only ([8b1b02c](https://github.com/chitrank2050/kedvio/commit/8b1b02c63aab13552824d6a90cc8014ee4c64ff7))
- **clients:** Add todo markers to disabled desktop adapter code ([0cdcfaa](https://github.com/chitrank2050/kedvio/commit/0cdcfaac5eb48559726c490e994920b514f03bf0))
- Replace generic error types with specific KedvioError variants ([6abcf8b](https://github.com/chitrank2050/kedvio/commit/6abcf8b3ceaf5147ff3357d2ab94f3f6aafc6312))
- Remove rtk CLI prefix instruction from CODEX_OPTIMIZER_INSTRUCTIONS ([6e233bb](https://github.com/chitrank2050/kedvio/commit/6e233bbbfa20a935f4b1e460137ef5ebbb71a95b))
- Apply RTK managed instructions handling to all adapters unconditionally ([2b21e3b](https://github.com/chitrank2050/kedvio/commit/2b21e3b419ff91e7cdbf998a9dbf6e59f5b9bb13))
- Extract client detection into helper function and add Claude and OpenCode support ([171b20b](https://github.com/chitrank2050/kedvio/commit/171b20b893b49d4e48ab645bf7df8b3500515d8f))
- Streamline metrics ledger loading and preserve test backup files ([d7d97db](https://github.com/chitrank2050/kedvio/commit/d7d97db0bc76d948b1e9f5907f57d427a0e9685c))
- Simplify RTK reset by clearing WAL/SHM files and removing fallback command ([800a3aa](https://github.com/chitrank2050/kedvio/commit/800a3aa57108cdcff5cf2585cb806f260a5c934b))
- Restrict RTK metrics reset to local binary and clean up SQLite WAL and SHM files ([3c97aca](https://github.com/chitrank2050/kedvio/commit/3c97aca54dc567ec54305812ed7948b6aca77970))


### Documentation

- Add V2 implementation plan and update README ([6638a53](https://github.com/chitrank2050/kedvio/commit/6638a53601ce76661bcb79112764297430701d00))
- Document V2 savings metrics, privacy boundaries, and architecture ([a2394ee](https://github.com/chitrank2050/kedvio/commit/a2394ee822c8077c971164f3477c28cb6bca92b4))
- Move metrics integration to hook accounting ([d83e606](https://github.com/chitrank2050/kedvio/commit/d83e606d1f6b372a35ee6420dd3989ddc3e7ca02))
- Organize V2 carryover and tech debt ([72a3961](https://github.com/chitrank2050/kedvio/commit/72a3961d029c9861a95e6f9d8ac9c2cdadfacf08))
- Preserve deferred savings snapshot task ([96d0f54](https://github.com/chitrank2050/kedvio/commit/96d0f544bdd94a2c7e02fa41fc04a42c0b835ebe))
- Mark accounting filters complete ([6569fb2](https://github.com/chitrank2050/kedvio/commit/6569fb273d60264aff6912f2e929f0322a97ee5e))
- Record existing portable test coverage ([ced6a42](https://github.com/chitrank2050/kedvio/commit/ced6a42d032434f807156026018c18a5ac4935c3))
- Defer optimizer until benchmark evidence ([1eb9019](https://github.com/chitrank2050/kedvio/commit/1eb9019e20f59fbe59cbb668b7b788f8f4dbbb09))
- Reconcile completed V2 checklist items ([cb8f37c](https://github.com/chitrank2050/kedvio/commit/cb8f37ccdda4417212fabd80aff5dde70a3510ca))
- Defer complete optimizer phase ([e477bfa](https://github.com/chitrank2050/kedvio/commit/e477bfac32faa2fa9b92ca2b002831cb35710220))
- Consolidate unfinished work into tech debt ([9198e18](https://github.com/chitrank2050/kedvio/commit/9198e185ac140f490aafb7e338056d362e51b96d))
- Update README for V2 status and commands ([57220ae](https://github.com/chitrank2050/kedvio/commit/57220ae752211193f80c33a07e6d1ed3cd4da028))
- Audit plan completion claims ([b7670e0](https://github.com/chitrank2050/kedvio/commit/b7670e078371a85b36920b49408a5c5b2dde4ef0))
- Document local Cargo workflow ([b0637dc](https://github.com/chitrank2050/kedvio/commit/b0637dce31c73597df1d019d828f0ed74f0b2813))
- Move Cargo workflow out of README ([1fe2fa0](https://github.com/chitrank2050/kedvio/commit/1fe2fa0ac5c7783e9c1124f7b45e07a5b981321c))
- Remove completed audit remediation implementation plan ([cfcf502](https://github.com/chitrank2050/kedvio/commit/cfcf502c5b3873c0632283640530b6e915284e9c))
- Add V2 UX setup client selection task to PLAN.md ([b4b6291](https://github.com/chitrank2050/kedvio/commit/b4b6291bdb0630f66f78cf5bedfecf5ecde9935b))
- Document release recovery and rollback ([5b1978d](https://github.com/chitrank2050/kedvio/commit/5b1978d0c86e0862a574dd1986ee9ae0cc9afaa8))
- Align V2 guidance with verified behavior ([8e1cbfa](https://github.com/chitrank2050/kedvio/commit/8e1cbfa9fc7bfae77221c2040e0a771d6febb2a1))
- Reconcile V2 completion evidence ([c24f658](https://github.com/chitrank2050/kedvio/commit/c24f6585627a70dfda17d87d53dfb8a6d0e43cf6))
- Reconcile deferred optimizer acceptance ([c94e051](https://github.com/chitrank2050/kedvio/commit/c94e051b368bb7ca0ec41a6e3293fbb3a3c36580))
- Record isolated V2 acceptance pass ([a9000bb](https://github.com/chitrank2050/kedvio/commit/a9000bb064e4c25e834ecaca4de0055b9b99522b))
- Record idle process acceptance limitation ([b04eb88](https://github.com/chitrank2050/kedvio/commit/b04eb886c3910da6adfd984b2bb0c98bf4faf351))
- Record refreshed ledger benchmark ([e2ffd55](https://github.com/chitrank2050/kedvio/commit/e2ffd554ecb0c08c52b5cd4a017f8ce74b06a00a))
- Record V2 host validation evidence ([80cc853](https://github.com/chitrank2050/kedvio/commit/80cc853e1cbcb04f3b60dc3e739a39f2cfb1065f))
- Record RTK aggregate host validation ([ce94748](https://github.com/chitrank2050/kedvio/commit/ce94748d9d2a1dc7d3a81bdd80c01b11d5b2ed81))
- Align release recovery and quality gates ([b746c58](https://github.com/chitrank2050/kedvio/commit/b746c58d189f86a231f088ccc654d66842c6d549))
- **plan:** Record optimizer client support boundaries ([f6c36ca](https://github.com/chitrank2050/kedvio/commit/f6c36ca781bf7ff5b40c3d7372199eb1ebc4fe22))
- **dev:** Clarify local and release command workflows ([7466ae1](https://github.com/chitrank2050/kedvio/commit/7466ae13e561136012b53841bcced3e7bd10794a))
- **plan:** Record optimizer benchmark measurements, test evidence, and client boundaries ([6d7efb8](https://github.com/chitrank2050/kedvio/commit/6d7efb8dc8c882d36d67341afaa9f27fa4534f9e))
- Update optimization plan with client execution priorities and validation scope ([a6b3c28](https://github.com/chitrank2050/kedvio/commit/a6b3c284fe750e4b61ea6e26fc2bc96473273fd0))
- **plan:** Record opencode native optimizer plugin adapter implementation ([3c35711](https://github.com/chitrank2050/kedvio/commit/3c357117d28a8e73f2371dc39de02e73f3c4995d))
- Document opencode native optimizer plugin in readme, architecture, and local workflows ([e5e42b4](https://github.com/chitrank2050/kedvio/commit/e5e42b4e343d3f18c4bd4891d64824f6666c1a7a))
- **plan:** Track dynamic mcp and tool toggle commands for context tuning ([ee116cc](https://github.com/chitrank2050/kedvio/commit/ee116cc9e47b4d6ec290a99ab5af3b1a627337aa))
- **plan:** Add serena context profiling and schema footprint optimization ([61770a4](https://github.com/chitrank2050/kedvio/commit/61770a43892fcf5cf4fde43f5d4ed25b39b7238e))
- Clarify offset and limit parameters for opencode read tool ([4cc3628](https://github.com/chitrank2050/kedvio/commit/4cc36280f863df31a9228c8c47356ab9c8deb5b5))
- Add Phase 10 to project plan for developer experience and documentation modernization ([1b6f86e](https://github.com/chitrank2050/kedvio/commit/1b6f86ed941f029db836ff886b65b9823e7ff57f))
- Overhaul root README and add comprehensive client and addon documentation ([4bf79f5](https://github.com/chitrank2050/kedvio/commit/4bf79f58063e205dd45e09190bcd5aef696c63ff))
- Update documentation and guides for clarity and readability ([087ffd8](https://github.com/chitrank2050/kedvio/commit/087ffd88b7237aef226acd5abc4a23fdfb53022f))
- Overhaul README ([7624ed2](https://github.com/chitrank2050/kedvio/commit/7624ed25faf3ee3f86962396e576bd497d0f0098))
- Reconcile completed items in plan ([0eea760](https://github.com/chitrank2050/kedvio/commit/0eea760fe431b6d3b079b9302e8fa4c37b0ca483))
- Reconcile plan milestones with completed v2 implementations and pre-public scope ([9b5842e](https://github.com/chitrank2050/kedvio/commit/9b5842e5143b9c79cde72b9e081f4154faf2b848))
- Add documentation index page ([b47b685](https://github.com/chitrank2050/kedvio/commit/b47b68578717eabfa2cc19e69ca7be44d3d7003d))
- Generate changelog with git-cliff and add navigation links ([4f32c79](https://github.com/chitrank2050/kedvio/commit/4f32c799b512f79573bf061eef99db0d8c586bc6))
- Streamline vulnerability reporting to github security advisories ([6652db8](https://github.com/chitrank2050/kedvio/commit/6652db8e8d113924af4f2c589105c3395e4a62b4))
- Add troubleshooting guide and link in docs index ([f69a00b](https://github.com/chitrank2050/kedvio/commit/f69a00b5bcf8b001d48e6b707c82bd26a04e5fef))
- Expand contributing guidelines with quality gates and architectural principles ([a346137](https://github.com/chitrank2050/kedvio/commit/a346137b88d7c67d8fd61ec5e8b2dff25dfd0c72))
- Add roadmap document for visual branding and post-public milestones ([476e9f5](https://github.com/chitrank2050/kedvio/commit/476e9f547bb767c9c3464ecc295785eee6b23d2d))
- Define v3 zero-daemon context optimization plan and update roadmap ([bef386a](https://github.com/chitrank2050/kedvio/commit/bef386a0625ad78927cd2a941cd0d3abad3a895b))
- Archive completed v2 implementation plan and reset plan for v3 ([5a39d31](https://github.com/chitrank2050/kedvio/commit/5a39d31b43468e6f5c8f9cee5661fa2eb8a95848))
- Add phase 7 skills-driven pre-public codebase and security audit to plan ([d4e55a0](https://github.com/chitrank2050/kedvio/commit/d4e55a0629ea9e5f9c46b8d3478ed9f5b3bfbb03))
- Expand phase 7 audit with full rust and posture skills matrix ([34a3cf7](https://github.com/chitrank2050/kedvio/commit/34a3cf743fc78284c62ac6f8bf07c5b0a15a75d5))
- Streamline phase 7 skills audit into direct actionable tasks ([6cfd31f](https://github.com/chitrank2050/kedvio/commit/6cfd31f87b1395bc601301fab167e94ee5c73c8e))
- **plan:** Integrate toon-style compacting into phase 3 and roadmap ([6fd543f](https://github.com/chitrank2050/kedvio/commit/6fd543f198608c43bed81942eebbcfb0370d87ad))
- Synchronize user-facing documentation with v3 context optimization capabilities ([508aa0d](https://github.com/chitrank2050/kedvio/commit/508aa0d6b557a07c64be75494d42c4933db6e6de))
- Add logo and tagline to README and mark brand identity as complete in roadmap ([fa50847](https://github.com/chitrank2050/kedvio/commit/fa508477a7ac37fa12588e94cb01d4ab6261fbae))
- Refresh README, update client docs, and add token optimization guide ([ab815da](https://github.com/chitrank2050/kedvio/commit/ab815da36dcab679a4f234709ec403d956c6c724))


### Testing

- Complete savings report phase ([6029c6d](https://github.com/chitrank2050/kedvio/commit/6029c6d65dc08f8fd3adee8ad45f88d17e7a9997))
- Bound hook accounting failures ([6267b17](https://github.com/chitrank2050/kedvio/commit/6267b1752aac2e78de36b7c7b891ed9177c83cf8))
- Cover metrics lifecycle contention and corruption ([798593c](https://github.com/chitrank2050/kedvio/commit/798593c5164b5bc09e296ce5710f02c8161e23d0))
- Verify ledger recovery after writer termination ([be0ddcd](https://github.com/chitrank2050/kedvio/commit/be0ddcd1d2662c234c4e978ab05e33f0ea35a8ad))
- Snapshot savings report output ([0fe5dd3](https://github.com/chitrank2050/kedvio/commit/0fe5dd3c741f38755271a39cc557c6b997addaa5))
- Benchmark bounded metrics ledger ([47ca9b5](https://github.com/chitrank2050/kedvio/commit/47ca9b524f1747d95f49f60f0bf20e8b1e91683b))
- Cover downloader failure boundaries ([c56f868](https://github.com/chitrank2050/kedvio/commit/c56f8688f8783a5db3396ea4ce539fb2e7774231))
- Validate categorized release notes ([918cdc1](https://github.com/chitrank2050/kedvio/commit/918cdc1059b19c1cb7de4a14464d473984f4d5b9))
- Cover fake clients and accounting failures ([f3a97c4](https://github.com/chitrank2050/kedvio/commit/f3a97c44828d5e42ee54b296fd111cc3f0e93967))
- Assert MarkItDown metrics omit source paths ([5c725b4](https://github.com/chitrank2050/kedvio/commit/5c725b40ac6dacf16f996e819ddb0082df91db7e))
- Cover RTK hook fail-open behavior ([d3fac04](https://github.com/chitrank2050/kedvio/commit/d3fac04722d6945f685de7f99efc421d39a717ae))
- **optimizer:** Verify transformation safety, facts preservation, and byte reduction ([ec804fd](https://github.com/chitrank2050/kedvio/commit/ec804fd1ac2f714274c545eb903a6c7bd27228cb))
- **optimizer:** Add deterministic failure, edge case, and lifecycle coverage ([e66d562](https://github.com/chitrank2050/kedvio/commit/e66d56214a045fff0d4ecfaf548d97c63503b05e))
- **optimizer:** Add no-cost Claude Code acceptance test with isolated profile ([d91cbf6](https://github.com/chitrank2050/kedvio/commit/d91cbf6135f5d921d24dfe3eac417db66fc6576a))
- **codex:** Add unit test coverage for hardened token economy instructions ([0b7df35](https://github.com/chitrank2050/kedvio/commit/0b7df35b2ae25cf382333d2fd987b2d49c042c8d))
- **optimizer:** Add representative corpus fixtures and fact preservation suite ([2c013ec](https://github.com/chitrank2050/kedvio/commit/2c013ec52647f193c4d846f7f11d3e60f7f9cade))
- **artifacts:** Add integration tests for reversible breadcrumbs and artifact recovery ([4f20fa2](https://github.com/chitrank2050/kedvio/commit/4f20fa20fe66e4107c4a7b6b21c801f1a13685d9))
- **cache:** Add integration tests for deterministic prompt cache alignment ([fe3e14d](https://github.com/chitrank2050/kedvio/commit/fe3e14de3a100ace80eeab154369801db841b6c8))
- **mcp:** Add schema validation constraints and toon fact preservation tests ([9642618](https://github.com/chitrank2050/kedvio/commit/9642618cccb3d5009517ef0621af5164ec6b6c42))
- Update managed instructions test assertion to check for outline ([af045db](https://github.com/chitrank2050/kedvio/commit/af045dbf6480805f52d88e7f4e36c739d7be05d0))


### CI/CD & Build

- Capture failure summaries ([23e30d3](https://github.com/chitrank2050/kedvio/commit/23e30d305d61bd531537a61892f829a541a0660d))
- Run portable tests in Linux container ([d0685f5](https://github.com/chitrank2050/kedvio/commit/d0685f579d00827d78cd92b93870409f3fc72709))
- Add scheduled macOS acceptance workflow ([d19f175](https://github.com/chitrank2050/kedvio/commit/d19f1757bbb8ba30711c22c4176b06b72d4c46b4))
- Summarize release publication ([3221a44](https://github.com/chitrank2050/kedvio/commit/3221a443b9d2665c105239e4c4d7dd711e30c68b))
- Install jq for portable hook tests ([92e9456](https://github.com/chitrank2050/kedvio/commit/92e9456f7233d4b0be62825fcbafeabe8ff9732d))
- Preserve rust path in portable container ([81466d5](https://github.com/chitrank2050/kedvio/commit/81466d5ffdd5c05f30b9a819a0ba516c3197e37b))
- Pin and constrain portable test container ([1aac254](https://github.com/chitrank2050/kedvio/commit/1aac25443a91bc22503709b320781ee576ba7ac2))
- Keep private macOS acceptance manual ([595b2b9](https://github.com/chitrank2050/kedvio/commit/595b2b9434e27a8890c891bdcbf0fec893372d37))
- Clarify macOS acceptance evidence ([915a5b5](https://github.com/chitrank2050/kedvio/commit/915a5b57f5cefea07d512641fd52abef1a1956aa))
- Skip cloud jobs while repository is private ([106052a](https://github.com/chitrank2050/kedvio/commit/106052a8d3d518173882a5814d17e7c2e304cb40))


### Maintenance

- Ignore .kedvio directory in gitignore ([d6c7b63](https://github.com/chitrank2050/kedvio/commit/d6c7b637c501ea80d498cc10654f54eaec2832ba))
- **dev:** Add local cargo workflow helper ([252dec7](https://github.com/chitrank2050/kedvio/commit/252dec7066dd930f6a3d9b7b54ed6d5728378509))
- Add github issue forms and pull request template ([f8333f3](https://github.com/chitrank2050/kedvio/commit/f8333f3839284f4e7d7194fa3693eb4b1c4f1f76))
- Expand gitignore patterns for additional artifacts, OS files, and runtime environments ([2dac938](https://github.com/chitrank2050/kedvio/commit/2dac938c3346ddc74c6f2866763d2b9d8004277a))
- Added assets - logo and banner ([eb46c84](https://github.com/chitrank2050/kedvio/commit/eb46c8438241e37da3ace828450f60bb82573bad))

</details>

---

## [0.1.0] - 2026-09-22
[Full Changelog](https://github.com/chitrank2050/kedvio/commits/v0.1.0)


### Features

- Initialize Kedvio project scaffolding and core configuration files ([7deefd6](https://github.com/chitrank2050/kedvio/commit/7deefd60f726ab445bb6bc4760d45a373c8b3096))
- Implement cli skeleton ([#1](https://github.com/chitrank2050/kedvio/pull/1)) ([0613755](https://github.com/chitrank2050/kedvio/commit/0613755523fa403aa827f29d7d7b1d5b10eeddd9))
- Implement state management, file locking, backups, receipts, and transactions ([#2](https://github.com/chitrank2050/kedvio/pull/2)) ([35ce7e0](https://github.com/chitrank2050/kedvio/commit/35ce7e00b19f0d86809830eb8f32cfbff4d51167))
- Secure download pipeline with checksums, staging, and safe archive extraction ([334ef58](https://github.com/chitrank2050/kedvio/commit/334ef58aedd1bb279a5332399860af35714cf5c6))
- Embed tool catalog with schema and no-latest linter ([#4](https://github.com/chitrank2050/kedvio/pull/4)) ([ccc2afc](https://github.com/chitrank2050/kedvio/commit/ccc2afcdc98a3a4cd5763795572ef67412e49616))
- **clients:** Add client detection and ClientAdapter trait ([105693a](https://github.com/chitrank2050/kedvio/commit/105693a55f55e7e70e00704ecf79b44f8e26c454))
- **clients:** Implement Claude Code adapter with config, hooks, and plugins ([e27ffff](https://github.com/chitrank2050/kedvio/commit/e27ffff877d829298bb96b782759d5c76cce91e9))
- Adapters for Claude Desktop and Codex (CLI + App share the same config) ([274ebc4](https://github.com/chitrank2050/kedvio/commit/274ebc4306af156c3d087228e890c9b6226d436a))
- Added support for OpenCode ([b2e5d5d](https://github.com/chitrank2050/kedvio/commit/b2e5d5df220daf420e94beaa7370144ae3461227))
- Shell Profile Manager ([952d385](https://github.com/chitrank2050/kedvio/commit/952d385408e89fb56a9cea05c7a5295405e0a731))
- Managed Python Runtime ([5b10c19](https://github.com/chitrank2050/kedvio/commit/5b10c191d0cc7679e0ae7451f278e174de2bc8c0))
- Managed Node Runtime ([c245e03](https://github.com/chitrank2050/kedvio/commit/c245e03befc8dff9577606a2beef5bbb8ac8a12c))
- Integration: Context7 ([ec9b1b2](https://github.com/chitrank2050/kedvio/commit/ec9b1b232dd207a4a10c0e4d747fb34985d070c2))
- Integration MarkItDown ([7c585ce](https://github.com/chitrank2050/kedvio/commit/7c585cedacdb08a7f7761d17f0563f2c845b0796))
- Implement Serena tool integration with multi-client context support and integration tests ([d3835a1](https://github.com/chitrank2050/kedvio/commit/d3835a1f2ac82317fc6ee925de5d53042b49749d))
- Codebase memory integration ([52ce307](https://github.com/chitrank2050/kedvio/commit/52ce307b97ea5a1aca2a5e530c06da48cf1d2ede))
- Ponytail integration ([09477ee](https://github.com/chitrank2050/kedvio/commit/09477ee1b63659714935d8590b0f70c06614463d))
- RTK integration ([6e070dc](https://github.com/chitrank2050/kedvio/commit/6e070dce6b35cfbe154946df32fbe9e20a9cebaa))
- Setup Orchestrator + Progress Reporting ([0ac725f](https://github.com/chitrank2050/kedvio/commit/0ac725f676e96ffae3db06ae38f3e7fbc8ba8f32))
- Doctor, Drift Detection, and Repair ([92622e3](https://github.com/chitrank2050/kedvio/commit/92622e3931191f9d909c8a19936f3b85d14cdfce))
- Add client targeting support to setup and plan commands ([d640061](https://github.com/chitrank2050/kedvio/commit/d640061b96e3ade38f1aea9a8d69d572280f2c69))
- Updates, Rollback, and Self-Update Check ([9901041](https://github.com/chitrank2050/kedvio/commit/9901041d2a96346da00f1335bd1ad84e02430f83))
- Updates, Rollback, and Self-Update Check ([8fcbb72](https://github.com/chitrank2050/kedvio/commit/8fcbb7202c656ca221ae4c79f7efb5b6d53303c9))
- Error Classification ([1d0252e](https://github.com/chitrank2050/kedvio/commit/1d0252e462c36a953294f4f467c241025271eb8f))
- State Migration ([b5afc76](https://github.com/chitrank2050/kedvio/commit/b5afc766c3cf704f80db44446b82a9b4dab30b26))
- Testing and Fixtures ([204aa8b](https://github.com/chitrank2050/kedvio/commit/204aa8b012cc0b6e0aea3c5fa5dee1366a5b683d))
- E2E Validation ([408eb42](https://github.com/chitrank2050/kedvio/commit/408eb42685245e6b53c64c20708e6689ad6a0644))
- Add release workflow recovery mode, and live acceptance documentation ([13407fd](https://github.com/chitrank2050/kedvio/commit/13407fdd808cab4fb7386eff3aa7be9da41bf011))


### Bug Fixes

- Bump time crate to 0.3.47 to resolve RUSTSEC-2026-0009 ([741319d](https://github.com/chitrank2050/kedvio/commit/741319d3b800c1ceb71ae18f5d6576de85868f5d))
- Improve version parsing and update allowed licenses ([8ca052f](https://github.com/chitrank2050/kedvio/commit/8ca052fa1b7cfbea81ec16e7c352261215217cc2))
- Gate release attestation by repository visibility ([a28fde1](https://github.com/chitrank2050/kedvio/commit/a28fde13aef3a30b0f8a9772fed4e8fa49f39866))
- Authenticate release tag push ([8de4048](https://github.com/chitrank2050/kedvio/commit/8de4048c6f33dae4cc3b4c8337268925ec84e05a))


<details>
<summary>Internal changes</summary>


### Refactoring

- Implement audit remediation with atomic configuration handling and robust hook mutation ([624d5c5](https://github.com/chitrank2050/kedvio/commit/624d5c59f45d8c38ac252427ac8f3b5a9575eeac))
- Updated integrations, tests, and Serena configuration ([08ffbc4](https://github.com/chitrank2050/kedvio/commit/08ffbc4093b7c3e51d1ec0d819a0eed2c4c77f19))
- Delegate client instruction checks to adapters ([93f75e4](https://github.com/chitrank2050/kedvio/commit/93f75e454815bf623e982c46f12338c5ba7ed0b7))


### Documentation

- Add local model and token efficiency guidelines to AGENTS.md ([688c5fc](https://github.com/chitrank2050/kedvio/commit/688c5fc962da429173f6cffb7ff8d466e607a957))
- Update plan to include RTK ([e54425f](https://github.com/chitrank2050/kedvio/commit/e54425f5d21ed51e85a9bd4df20827e917768f8a))
- Mark plan acceptance criteria as completed ([320e2bd](https://github.com/chitrank2050/kedvio/commit/320e2bd60456ae45b85967f071f28ebab9bd31fa))
- Align agent guidance with V2 and release policy ([0c0d70a](https://github.com/chitrank2050/kedvio/commit/0c0d70a660dde920a9facf8177b22fa16b1a0bfd))


### CI/CD & Build

- Add cargo-deny audit job to pipeline ([33900ee](https://github.com/chitrank2050/kedvio/commit/33900eeec1231fe0b7752d554c27d8fe459b989e))
- Set checkout fetch-depth to 0 and provide token for paths-filter ([2e0ec20](https://github.com/chitrank2050/kedvio/commit/2e0ec204eba008d7b5c473692d8a44ee34e208fb))
- Install cargo-deny action and update zizmor security configuration ([771a7f7](https://github.com/chitrank2050/kedvio/commit/771a7f799b95c94041acb2e318f82a6f0568c2b1))


### Maintenance

- Add lefthook configuration for git hooks ([6485c62](https://github.com/chitrank2050/kedvio/commit/6485c62d2dad5f5a2feea033fc7baf1e38489985))

</details>
