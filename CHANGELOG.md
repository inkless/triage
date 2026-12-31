# Changelog

## [0.9.0](https://github.com/inkless/triage/compare/v0.8.0...v0.9.0) (2026-12-31)


### Features

* **auto:** configure the auditor's Codex model and reasoning effort ([8a51a76](https://github.com/inkless/triage/commit/8a51a760f5207d2447052084b33b3763bb6910a8))
* **auto:** switch the auditor between Codex and Claude ([03838c8](https://github.com/inkless/triage/commit/03838c8c28111c5fb905f343c5102f90cd5c3af7))


### Bug Fixes

* auditor update ([7a8c274](https://github.com/inkless/triage/commit/7a8c274e5eba2823269e4820d0117dd7957f4e45))
* **auto:** audit a scraped prompt once when its tool name resolves ([62cebcc](https://github.com/inkless/triage/commit/62cebccc8f61466a8f8c5d2bba9a40ba3e46e1fa))
* **auto:** keep MCP tools out of the Claude auditor without strict config ([130e749](https://github.com/inkless/triage/commit/130e749b08d0c0f4bee76736d0e0a218289f4260))
* **auto:** leave Codex's sign-in in its file ([f61302e](https://github.com/inkless/triage/commit/f61302e04eb48b8cdf4097d089a477d9ca853106))
* **auto:** let the auditor decide managed-settings prompts ([42aae60](https://github.com/inkless/triage/commit/42aae6032d127450062d50b1dd0990faeb20178f))
* **auto:** match Claude permission prompts by shape, not exact text ([7d2dad6](https://github.com/inkless/triage/commit/7d2dad6489779395ed31641450b15f59cdcf2acd))
* **auto:** use GPT-6 Luna for audits ([5f24f79](https://github.com/inkless/triage/commit/5f24f79d4c81f9c17d4b81bff67e94c4f5e4c0d8))
* **codex:** ignore zombie processes during discovery ([97f9f82](https://github.com/inkless/triage/commit/97f9f8239dc016b4720177ad0a301917d763611d))

## [0.8.0](https://github.com/inkless/triage/compare/v0.7.0...v0.8.0) (2026-11-15)


### Features

* **agents:** discover sandboxed harnesses by container label ([#38](https://github.com/inkless/triage/issues/38)) ([1ca2dfd](https://github.com/inkless/triage/commit/1ca2dfdbd36237d46bd7b66a0a1db86fba94ed16))
* **agents:** list opencode and pi panes ([#31](https://github.com/inkless/triage/issues/31)) ([d65b4df](https://github.com/inkless/triage/commit/d65b4dfdba561c11fd94a504d4ca5c09a8b3c344))
* **agents:** show cost and tokens for opencode and pi rows ([#34](https://github.com/inkless/triage/issues/34)) ([5d52320](https://github.com/inkless/triage/commit/5d52320ee3a8e44d8927129b44a1ee5f227f339a))
* **approve:** approve, deny and interrupt opencode sessions through their server ([#36](https://github.com/inkless/triage/issues/36)) ([4c8fa01](https://github.com/inkless/triage/commit/4c8fa01e7c4ed59c4484c9ab8eebf8b03718a6e1))
* **mail:** session identity and out-of-band mail for opencode and pi ([#35](https://github.com/inkless/triage/issues/35)) ([89d2cf7](https://github.com/inkless/triage/commit/89d2cf71eafef520e5008737fb9c8ff82e86c82e))
* **send:** send from opencode and pi panes under a pane-derived sender ([#32](https://github.com/inkless/triage/issues/32)) ([d65b4df](https://github.com/inkless/triage/commit/d65b4dfdba561c11fd94a504d4ca5c09a8b3c344))


### Bug Fixes

* **agents:** name pane-only rows from session or tmux window ([#37](https://github.com/inkless/triage/issues/37)) ([9eb5c53](https://github.com/inkless/triage/commit/9eb5c53e22df79330ce1231eaf476d7d20bc72df))
* **auto:** accept a session name in the prompt's bottom border ([8d1382f](https://github.com/inkless/triage/commit/8d1382f1383b1d09f4bd093273f5b49b5b8f0b51))
* **auto:** explain auditor denials to agents ([e657203](https://github.com/inkless/triage/commit/e6572032d27ee8261df3a4b26207dc3c17be3a8d))
* **auto:** never auto-approve plans or free-text questions, and report unreadable prompts ([b0990d4](https://github.com/inkless/triage/commit/b0990d42c78b8f9efb903cb4f07c0e9781a8856f))
* **codex:** pair daemon threads with their pane by pane title ([dafd3b5](https://github.com/inkless/triage/commit/dafd3b5975be8a2130973d5c821813f08643782f))
* **hooks:** stop Linux mail waiters from waking themselves ([#30](https://github.com/inkless/triage/issues/30)) ([3ef43a2](https://github.com/inkless/triage/commit/3ef43a237fcebc75d104fd585ec00a63209f1ca3))
* **transport:** reap detached nudge helpers ([#39](https://github.com/inkless/triage/issues/39)) ([c573ec8](https://github.com/inkless/triage/commit/c573ec8c94ae99ce0e8690f65fcb33d39d1dc2e5))
* **tui:** keep key input responsive while sessions refresh ([#33](https://github.com/inkless/triage/issues/33)) ([f4c6acc](https://github.com/inkless/triage/commit/f4c6acc22c38c78bdae405b5e5e6c08bfacb0c0f))

## [0.7.0](https://github.com/inkless/triage/compare/v0.6.2...v0.7.0) (2026-10-27)


### Features

* **approve:** add triage approve for peer permission prompts ([#28](https://github.com/inkless/triage/issues/28)) ([897e05e](https://github.com/inkless/triage/commit/897e05e7d4d2f4fcf87094b1b771fee8f2f0eb34))


### Bug Fixes

* **approve:** recognize prompts whose tool header scrolled off screen ([c163bf5](https://github.com/inkless/triage/commit/c163bf5de0f9e7ec9532c924413f27ba450109b4))
* **approve:** say which prompt check failed ([4668861](https://github.com/inkless/triage/commit/466886161060ffad5220103b58a34a6d2c1497be))
* **auto:** audit each prompt in a Blocked spell, not just the first ([8879239](https://github.com/inkless/triage/commit/8879239205c3b76fd3e2844783a15b3b0f32c6e6))
* **auto:** leave user questions for human input ([#26](https://github.com/inkless/triage/issues/26)) ([0213384](https://github.com/inkless/triage/commit/0213384011c72d2782d6fbb969b6c57880d13ca4))
* **auto:** write each audit log entry in one call ([b6342a9](https://github.com/inkless/triage/commit/b6342a9dd0a36fa9053e1262a14fa7462b57d394))
* **codex:** detect detached daemons and hide completed threads ([2b11b37](https://github.com/inkless/triage/commit/2b11b379c8dee22b70ee4930047e6555d29e6ae9))
* **discovery:** hide orphaned idle Claude sessions ([edbf5c9](https://github.com/inkless/triage/commit/edbf5c91c168a2d5dc3cd30b7770fef007751861))

## [0.6.2](https://github.com/inkless/triage/compare/v0.6.1...v0.6.2) (2026-10-06)


### Bug Fixes

* **messaging:** isolate Codex threads on shared app-server ([#24](https://github.com/inkless/triage/issues/24)) ([45854ed](https://github.com/inkless/triage/commit/45854edcc0aa23bed1194821d2a887f0b0ae501e))

## [0.6.1](https://github.com/inkless/triage/compare/v0.6.0...v0.6.1) (2026-09-30)


### Bug Fixes

* discover Codex app-server sessions ([e65a8b7](https://github.com/inkless/triage/commit/e65a8b78caffc516f8e0b455db967442ec8d3808))
* distinguish Codex panes sharing a working directory ([3ec4d2a](https://github.com/inkless/triage/commit/3ec4d2a66f34461d9b3d8d60ad5cf59863ce0227))

## [0.6.0](https://github.com/inkless/triage/compare/v0.5.0...v0.6.0) (2026-09-28)


### Features

* deliver peer messages through a mailbox and native agent hooks ([#19](https://github.com/inkless/triage/issues/19)) ([c5b26e8](https://github.com/inkless/triage/commit/c5b26e8e27af3827c42bcc8283b01ff816827ead))
* offer SendMessage as a reply channel between Claude sessions ([#22](https://github.com/inkless/triage/issues/22)) ([045769f](https://github.com/inkless/triage/commit/045769fd6ea7493839fdc2175ea2c4ccd4454e3d))


### Bug Fixes

* bound the auditor subprocess and exempt it from the mailbox waiter ([#21](https://github.com/inkless/triage/issues/21)) ([b516568](https://github.com/inkless/triage/commit/b5165687928bc0a0dfa039da0a4ef1d0bf4b9b7a))
* derive triage send sender from tracked agent session, not --from ([7d0f7eb](https://github.com/inkless/triage/commit/7d0f7ebc480ffbb93823f19788b494e9b770481c))
* distinguish startup services from interrupt-blocking tasks ([d8e5ba6](https://github.com/inkless/triage/commit/d8e5ba6cdcfae7c00bc304251546738edf0252d8))
* paste peer messages in the compact form when a target has no hooks ([#20](https://github.com/inkless/triage/issues/20)) ([988914f](https://github.com/inkless/triage/commit/988914f1c868c81696f6bbecbfea61fd5045cd68))
* resume Codex lifecycle after continued work following final answer ([c730495](https://github.com/inkless/triage/commit/c73049580366c9f46f1650782a3729b1fa6f98db))

## [0.5.0](https://github.com/inkless/triage/compare/v0.4.3...v0.5.0) (2026-09-16)


### Features

* report quiet Codex turns and add guarded interrupt ([cbeb994](https://github.com/inkless/triage/commit/cbeb99481d45a0bc4baf4cef671f20e49e4306f8))


### Bug Fixes

* **ci:** format tmux expression ([804c353](https://github.com/inkless/triage/commit/804c353df5a3c464421c9fcf68cdd36c2ccea86d))
* **codex:** keep active turns out of done state ([#17](https://github.com/inkless/triage/issues/17)) ([e3f893a](https://github.com/inkless/triage/commit/e3f893aa54ea2b69142c3fe52a1adbe2327b4496))
* distinguish Codex composer animation from drafts ([350e7fb](https://github.com/inkless/triage/commit/350e7fbf68274ecc0b67c2b843a7a76b14705034))
* protect Codex drafts during message delivery ([0042ed7](https://github.com/inkless/triage/commit/0042ed7de14f110be19a97980887aba9080f32f6))
* surface Codex discovery failures explicitly ([29415c3](https://github.com/inkless/triage/commit/29415c39c3382d8da7e594ace108990f1bedf25c))

## [0.4.3](https://github.com/inkless/triage/compare/v0.4.2...v0.4.3) (2026-09-04)


### Bug Fixes

* **sessions:** detect blocked prompts while Claude reports idle ([#13](https://github.com/inkless/triage/issues/13)) ([f54c092](https://github.com/inkless/triage/commit/f54c0922d85f4db1ef35d89c84689d7e0813e384))
* **tmux:** match permission-prompt footer by prefix, not exact line ([a70a3da](https://github.com/inkless/triage/commit/a70a3dadc897b86a15c1f7d2b113a1201accfc88))
* **tmux:** pin new-window to a real session when $TMUX is unset ([90ffbfd](https://github.com/inkless/triage/commit/90ffbfd4fc7992c6444eb5180b4c4d65bb8a08bd))

## [0.4.2](https://github.com/inkless/triage/compare/v0.4.1...v0.4.2) (2026-08-25)


### Bug Fixes

* **auto:** separate human choices from routine approvals ([#11](https://github.com/inkless/triage/issues/11)) ([5e6e2f5](https://github.com/inkless/triage/commit/5e6e2f5783fadb334245f30f36af0bc83b28a4d4))
* honor fresh busy session metadata ([#9](https://github.com/inkless/triage/issues/9)) ([9bf31ce](https://github.com/inkless/triage/commit/9bf31ce49c65163820fe5124fc7b65d1dc6cc098))
* **sessions:** count active background workflows as working ([#12](https://github.com/inkless/triage/issues/12)) ([6a2cd53](https://github.com/inkless/triage/commit/6a2cd53df9d62cca91510a5857d35539bc24469a))

## [0.4.1](https://github.com/inkless/triage/compare/v0.4.0...v0.4.1) (2026-08-02)


### Bug Fixes

* linux errors ([2127f45](https://github.com/inkless/triage/commit/2127f451e444512481bfff390ee81890ef6ddeca))
* **sessions:** prefer useful labels and defer auto alerts ([#7](https://github.com/inkless/triage/issues/7)) ([fb819bc](https://github.com/inkless/triage/commit/fb819bc9e5e44bc2e83521ae04fe58cd838818c4))

## [0.4.0](https://github.com/inkless/triage/compare/v0.3.0...v0.4.0) (2026-06-05)


### Features

* relocate reply to a visible compose surface (panel or bottom bar) ([#5](https://github.com/inkless/triage/issues/5)) ([4439251](https://github.com/inkless/triage/commit/4439251f389cf3ccdcb09de4b729b7f360f7935e))

## [0.3.0](https://github.com/inkless/triage/compare/v0.2.0...v0.3.0) (2026-06-05)


### Features

* live preview rail (p, right/bottom) + l audit-log alias ([#3](https://github.com/inkless/triage/issues/3)) ([82a7a9b](https://github.com/inkless/triage/commit/82a7a9b812c68335abd4b3a676172d6cb1f60ae1))


### Bug Fixes

* drop Claude --bg-spare daemon sessions from discovery ([#2](https://github.com/inkless/triage/issues/2)) ([ab18f74](https://github.com/inkless/triage/commit/ab18f74eaf86a7a6317fdd94daf58d64f4ee915e))

## [0.2.0](https://github.com/inkless/triage/compare/v0.1.0...v0.2.0) (2026-06-04)


### Features

* ^J/^K nav in filter mode (vim-style alt to ↑↓) ([18a71df](https://github.com/inkless/triage/commit/18a71dffeeaff4f1a01e8db59307eeebd8e18289))
* add `triage agents whoami` ([c1e721b](https://github.com/inkless/triage/commit/c1e721be81bd2d7a2a5b23f17233db623d2bcc9f))
* add agent launch CLI ([796a13e](https://github.com/inkless/triage/commit/796a13e757c368cfaab6fc035c285360fd475fdc))
* add guarded agent messaging CLI ([20949b0](https://github.com/inkless/triage/commit/20949b02571ff6b93fea6623181f6982ed65c950))
* add keybinding help overlay ([87e1740](https://github.com/inkless/triage/commit/87e1740fcd4e00997d1d4c28b01c63f52a9d9adf))
* add new agent launch shortcut ([2e79a41](https://github.com/inkless/triage/commit/2e79a412fd14908e5e7593c7c656e772be6fe6e4))
* add tui reply composer ([1633ff0](https://github.com/inkless/triage/commit/1633ff06107b7ec75b0cbf9a8cc8a0e48b37c7a3))
* allow H audit log overlay regardless of auto mode ([65188c4](https://github.com/inkless/triage/commit/65188c4021e91a9170a25610ad67ef417c27aae7))
* auto-detect zoom-on-jump by pane width ([cbd6de4](https://github.com/inkless/triage/commit/cbd6de4ad284be6b74fca9f70350d04e9dd4e948))
* block sends to a target with unsent composer text ([52b4be1](https://github.com/inkless/triage/commit/52b4be1736a3e3a2ecb640b3aae1584f6d552479))
* classify "stuck busy" as Blocked ([a5222be](https://github.com/inkless/triage/commit/a5222befe3ec438052f7a5b510e06865bd09cad7))
* clear filter after a successful Enter-jump ([69906c4](https://github.com/inkless/triage/commit/69906c496c42207e365414baef42a7198e0e3ac7))
* config.toml + ntfy phone push ([64482d1](https://github.com/inkless/triage/commit/64482d1e44b4c5491d47cf8931b6ba47c678d329))
* configure approval mode ([9c2527b](https://github.com/inkless/triage/commit/9c2527b287f2805878f066bebdbc4013c518289f))
* consolidate triage-jump.sh + triage-preuse.sh into the binary ([3b5d067](https://github.com/inkless/triage/commit/3b5d0674bfbbe3affa37919f5664df020b8fce4c))
* cost visibility + full-pane scrape for hook-less audits ([fb4a76f](https://github.com/inkless/triage/commit/fb4a76fe487443e7124f4dbcc0eb5d74148435fc))
* cross-session cost rollup — $ overlay + `triage cost` CLI ([d0cab14](https://github.com/inkless/triage/commit/d0cab14f12498d303deca36cf4b9ddcf76db586c))
* custom AppIcon for triage-notify.app ([d2fd265](https://github.com/inkless/triage/commit/d2fd26521b2f841fb2c98270f0e1889d2fa20bff))
* defer phone push for auto-mode Blocked; fire only on auditor WAIT ([9af9191](https://github.com/inkless/triage/commit/9af919101dfadd0f30ea22982559d6eeb31791f0))
* detail pane — context-window % and agent's latest text ([0dbeb1b](https://github.com/inkless/triage/commit/0dbeb1becbaacdd960fd7bc236806012a294b3db))
* Enter in filter mode jumps directly (single-keystroke confirm + go) ([6c8f33a](https://github.com/inkless/triage/commit/6c8f33a275f3f08104bc706fede655e6a6291c82))
* error on unrecognized args instead of launching TUI ([662189d](https://github.com/inkless/triage/commit/662189d9c758d917f90b37e32c6f8cae7957783b))
* feed recap context to auditor + loosen prompt to allow routine repo ops ([cc97594](https://github.com/inkless/triage/commit/cc9759469baaa6864bd76c7c80a08dd86f726fd4))
* filter-mode nav + readline keys (^W / ^U) ([17bb9b9](https://github.com/inkless/triage/commit/17bb9b9338ac0388dc0b3823872e6c4d2b7a9b09))
* H toggles audit-log overlay (auto-mode history) ([736af36](https://github.com/inkless/triage/commit/736af369562dd9b8b09b218fb5099e7b3a308a68))
* n/N priority hop, popup-mode launch, drop filter ([59564c0](https://github.com/inkless/triage/commit/59564c0c32d4bf28d247d4b814c1118fe484ac59))
* pin sessions to the top with `*` ([2bdb849](https://github.com/inkless/triage/commit/2bdb849d8f935405024c73dd545b35b15349d3e5))
* replace terminal-notifier with triage-notify Swift helper (UNUserNotificationCenter) ([b23ba4c](https://github.com/inkless/triage/commit/b23ba4c18ad4c7d6399a0f6b74a27d982f0d0a9f))
* restore / filter (matches session name + cwd) ([4c40475](https://github.com/inkless/triage/commit/4c40475cbc785dc85ffb1c637275da1377834ca8))
* richer detail pane (full tool_input, auditor in-flight, event timing) ([db322e1](https://github.com/inkless/triage/commit/db322e1fcb1391f0d60a4e68400822bcbd72e092))
* runtime toggle for ntfy phone push (key `p`) ([3cdf288](https://github.com/inkless/triage/commit/3cdf288de43b3b4f7650569abb6f6182dc152de9))
* show auto mode in header ([555b360](https://github.com/inkless/triage/commit/555b360e1eb2ecdbcd7e9164ee14a9121998f73f))
* show Codex tokens in cost overlay ([47260f5](https://github.com/inkless/triage/commit/47260f563ff7cb940557dab9bffd3a31a2e38212))
* show header mode status ([088a275](https://github.com/inkless/triage/commit/088a27534b87e5e6a1c04752d68c41ebb6b6aa46))
* show model name + (1M) tag in detail header (deterministic via settings.json) ([2369ba4](https://github.com/inkless/triage/commit/2369ba4cb473ec1b96edcfa3c9da78d49c6c084b))
* signal accuracy, perf, mute persistence, notifications, approve/deny ([7ff9c54](https://github.com/inkless/triage/commit/7ff9c549b92af25c21266d67719e7919ce5b6724))
* silent attach + tombstone pane_id (phase 1 robustness) ([f4ea7d5](https://github.com/inkless/triage/commit/f4ea7d5bcec15c9ded81f21935f5a9f13ce1449e))
* split exit/zoom flags + uniform selected-row highlight ([e51c7f3](https://github.com/inkless/triage/commit/e51c7f3f3422b560f5ab06ae34a5d559434cdce6))
* support Codex sessions in triage ([c601db1](https://github.com/inkless/triage/commit/c601db1dfe0128fdf8ccaac8d9f86b15c9510556))
* T-51 — idempotent hook installer with dry-run + uninstall ([493ca18](https://github.com/inkless/triage/commit/493ca18a52decd740dd547c9c620319580d7631f))
* T-56 autonomous mode + SESSION tmux-name fallback ([1edbf0a](https://github.com/inkless/triage/commit/1edbf0a2f457b8fba178602b7c3d80a2709ad28e))
* thin divider between pinned and other sessions ([22d5c54](https://github.com/inkless/triage/commit/22d5c545e09ba9c3c49c584f2212a2e2ba90dfe8))
* top-level --help / -h handler ([b3cba82](https://github.com/inkless/triage/commit/b3cba8265547417cac8616755b974d6e5cf10348))
* triage notify &lt;message&gt; — one-shot ntfy push CLI ([7c05020](https://github.com/inkless/triage/commit/7c05020593d4c9a14ae02afb4304e37830d2da3a))
* triage notify fires desktop banner + phone by default ([c15bb8b](https://github.com/inkless/triage/commit/c15bb8b133b0f634634454140f84e6a38ddcc0ea))
* vim keys + cache for audit-log overlay ([d412351](https://github.com/inkless/triage/commit/d41235183ae7c02cb810b1ec8c0b93173af8e0b0))
* watch-session keybinding (w) — fire on every work → done ([babec73](https://github.com/inkless/triage/commit/babec73f34d111232ca138eacef656ce81b68336))


### Bug Fixes

* add tmux discovery fallback ([154840f](https://github.com/inkless/triage/commit/154840f4f8394273533090bd320db90539dd37a5))
* auto-zoom by client width, not pane width ([c5fa202](https://github.com/inkless/triage/commit/c5fa2024a01a0f70446395331157bc2aabe7fc6c))
* autonomous mode plumbing (prompt fallthrough, full tool_input, hook claim handshake) ([7c23474](https://github.com/inkless/triage/commit/7c23474006affc5d9e4f620b784b7a2335a70471))
* bump auditor --max-budget-usd 0.05 → 1.00 ([ab35a3a](https://github.com/inkless/triage/commit/ab35a3aed96d56a8f876625bf4964cae8f002268))
* collapse duplicate sessions sharing a tmux pane ([efd8af4](https://github.com/inkless/triage/commit/efd8af41c62af1cc2d40d1b961ab3cb88adb6235))
* dedupe session cost by message.id (~2-3x overcount) ([6579966](https://github.com/inkless/triage/commit/6579966aaaa96ba75f7f0ab29cabec95ebb56f35))
* detect 1M context window (env var, model tag, or peak observation) ([d29e4d4](https://github.com/inkless/triage/commit/d29e4d4e56a60cb6f77ba89fccff62b1ecb9667c))
* deterministic Blocked via pane content; revert stuck-busy time rule ([cbfd3e0](https://github.com/inkless/triage/commit/cbfd3e093489a5b86d208300538abd1cfdaea889))
* don't treat faint placeholder text as unsent input ([51625a2](https://github.com/inkless/triage/commit/51625a21114b19762babac99f7d15a1653d3fd1b))
* drop literal "1" from approve send-keys (Enter is enough) ([1f25639](https://github.com/inkless/triage/commit/1f25639e5cb6dae648108b2fb1e7456702a75263))
* filter useless window_name labels ([tmux] / nvim / fish / etc.) ([0962f9b](https://github.com/inkless/triage/commit/0962f9b4c205d027ac3d215307f274d2aed79c9b))
* harden blocked-session approval flow ([ec5ff7c](https://github.com/inkless/triage/commit/ec5ff7cf9b3101a1f32ce818cb8f3fdff410fa4d))
* honor sessions JSON status=busy in prompt-freshness gate ([c9a875a](https://github.com/inkless/triage/commit/c9a875a9b4a2f06190f75bd1dada537f4de3b391))
* keep Codex aliases across child threads ([ad7c4bc](https://github.com/inkless/triage/commit/ad7c4bc8d459881e821810781976b8d675047778))
* locate running triage by pid+pane_id, not command name ([bc1ea6f](https://github.com/inkless/triage/commit/bc1ea6f35a3ed4ec1272a07df5b932d454e15b0e))
* make pin and mute mutually exclusive ([b388ce6](https://github.com/inkless/triage/commit/b388ce6ad3fdf3d897c8fd2467ca17bf74cc4a23))
* notification click — quote bundle ID in AppleScript activate ([73662a2](https://github.com/inkless/triage/commit/73662a2840b0cae2e81e55a13db8e7fd2f7b3243))
* notification click — unset TMUX + use open -b for activate ([0d692fc](https://github.com/inkless/triage/commit/0d692fc011554cb617035f7b6c58f60efb6fdf14))
* NSApp-based notify helper — clicks land + no "not responding" dialog ([442d2aa](https://github.com/inkless/triage/commit/442d2aab023b4237150ba60f38ada492a8e704e6))
* pair transcripts by sessionId first, greedy as fallback ([a5d7477](https://github.com/inkless/triage/commit/a5d74770b35e116f35af425536b44a35433e9fbf))
* PID-based triage-pane detection in --jump-to-self ([6885fcc](https://github.com/inkless/triage/commit/6885fcc3eb6a344a30ee50efc1f5dfa1eda0323e))
* pin window in focus_and_maybe_zoom too ([48a4238](https://github.com/inkless/triage/commit/48a42383ad70b172928c4f2acf8d7b21da886df8))
* preserve aliases across state saves ([ed38f50](https://github.com/inkless/triage/commit/ed38f5032c7c1d8a37c131e880a7fc7cda072e02))
* record pane_id in .alive + reuse pane via respawn-pane on stale exit ([171730b](https://github.com/inkless/triage/commit/171730b3e7043a6afc891c795645bb023f93724c))
* reuse running triage pane ([b0c5aa8](https://github.com/inkless/triage/commit/b0c5aa8ce7c7ed017606e721c9c5c6b9ba31cf11))
* send-gate denies only no-pane or visible prompt ([e59c562](https://github.com/inkless/triage/commit/e59c562bc142652fd58855eb16ff262f75bfc06c))
* share agent display labels ([08e1151](https://github.com/inkless/triage/commit/08e11514d0aeee316526a8ed3d123689838894b5))
* stage triage-notify.app to ~/.config/triage so cargo-installed binary finds it ([489076b](https://github.com/inkless/triage/commit/489076bef37bc0dc8925ba8fea86ae73912f9789))
* start rename aliases empty by default ([99dda32](https://github.com/inkless/triage/commit/99dda32aecaf3d5463903e3dc3199df1b4ac8abb))
* surface `w` watch shortcut in the footer hint ([ff917e0](https://github.com/inkless/triage/commit/ff917e0f11e1262aa2b9b68036a635009b6f50d0))
* **triage-notify:** launch via open -na + two-mode helper for click delivery ([6645f00](https://github.com/inkless/triage/commit/6645f0098d6fa9e675a82fe8c0040c1e4e758318))
* tune zoom-on-jump for iPad + pin window in jump_to ([e4649ac](https://github.com/inkless/triage/commit/e4649acc81419931eeeb92dcc8f0f30e894585eb))
* **ui:** row highlight uses REVERSED modifier instead of bg(DarkGray) ([6c5168f](https://github.com/inkless/triage/commit/6c5168fa6b45a701a6a34a4db73fac0e0297ec9f))
* use fleet-wide peak for 1M context detection ([09156c3](https://github.com/inkless/triage/commit/09156c30f2036b33c2550c30d35b1a3a38c8b631))
* use tmux window_name as session-label fallback ([ba50f89](https://github.com/inkless/triage/commit/ba50f89de9deb8fd98685ccd5562a4863da94c23))
