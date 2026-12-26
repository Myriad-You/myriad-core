# 共用核心（myriad-core-ffi）

本仓库 2026-10-26 带着历史从 [Myriad](https://github.com/Myriad-You/Myriad) 拆出来（原来在它的 `crates/` 和 `shared/` 下，这份说明原来是它的 `docs/development/SHARED_CORE.md`），各端按一个提交钉住本仓库。

站点以外的平台（目前是 macOS 原生 App）要和站点上的她说同样的话、按同样的规则变心情，所以不各自抄一份规则，而是链接同一份 Rust 代码。`crates/myriad-core-ffi` 把纯规则 crate 包成一个静态库，对外只有一个 JSON 进、JSON 出的 C 入口。

站点后端不经过它，照常直接依赖 `myriad-merope`、`myriad-agent-rules` 等 crate（Myriad 用 git 子模块钉住本仓库）。

## 边界

- **只收纯 crate。** 现在是 `myriad-merope` 和它依赖的 `myriad-agent-rules`，以及同步她的数据用的 `myriad-persona-sync`（格式、规范字节、时钟、比对），其中规范字节在 `myriad-canonical`（单独一个 crate：只保持她的连接的一端链接它和 `myriad-her-link` 就够，不带她的规则）和多端的日志规则 `myriad-persona-log`（信封、版本向量、合并、遗忘、折叠、执笔权、时钟），「她的连接」帧的规则 `myriad-her-link`，子机核心 `myriad-link-child`（任何一端接上她的主机都要的连接层，只依赖 `myriad-her-link`，不带她的规则；见「子机核心」），以及客户端看屏幕时的宿主过滤 `myriad-perception-filter`，她的节点 `myriad-nodes`。不引入 tokio、reqwest、sea-orm，也不读写文件或网络。
- **每个调用都是输入的纯函数。** 现在几点、她的时区、心情这些状态都在输入里；库不读进程的时钟、时区和环境。crate 里的规则因此不用 `chrono::Local`：她的时区由调用方传入，后端传 `merope::clock::zone()`，现在就是进程时区（容器里 `TZ=Asia/Shanghai`）。
- **一个二进制里只能有一个 Rust 静态库。** 两个 Rust staticlib 会在 std 符号上冲突。别的平台将来要用的纯 crate，都并进这一个库，不另建。
- **密钥不进来。** 规则拿不到任何宿主密钥或凭据，错误信息里也没有。

## ABI

头文件：`crates/myriad-core-ffi/include/myriad_core.h`。

```c
MyriadCoreBuf myriad_core_call(const char *name, const uint8_t *input, size_t len);
void myriad_core_buf_free(MyriadCoreBuf buf);
```

| `status` | 含义 | 缓冲区内容 |
| --- | --- | --- |
| 0 | 成功 | 调用的输出 JSON |
| 1 | 没有这个调用 | `{"error":{"kind":"unknown_call","message":…}}` |
| 2 | 输入不对（不是 JSON、缺字段、多字段、类型不对、名字为空或不是 UTF-8） | `{"error":{"kind":"bad_input",…}}` |
| 3 | 调用里 panic（库内捕获，不跨 FFI 展开） | `{"error":{"kind":"panic",…}}` |

- 返回的缓冲区归调用方，用完交给 `myriad_core_buf_free` 一次。`ptr` 为空的缓冲区可以安全地交回。
- `input` 为空指针且 `len` 为 0 时按 `{}` 读。
- 字段名 camelCase；输入拒绝未知字段，拼错不会被静默忽略。
- 时间是 Unix 微秒（`i64`）。她的时区是 IANA 名（`Asia/Shanghai`）或固定偏移（`+08:00`）。用名字，是因为夏令时会挪动一天的边界，而且各平台要拿同一个名字。
- 浮点按位一致：`serde_json` 开了 `float_roundtrip`，平台侧用最短往返表示编码即可。

现在是 `ABI_VERSION` 8（2026-12-15 起：`memory.write` 多了可选的 `evidence`、`refs`、`happened`，和 2026-12-21 起的 `wordsAt`（正文什么时候改的；这时还没有哪一端发布过 ABI 8，所以不再升，只是钉在 12-15 到这次之间的分支提交会把带它的正文扣下，不能单独发），实体多了一种 `on_mind`（她心里挂着的事，`state.write` 的 `state:on_mind:own` 和 `state:on_mind:owner`），`myriad.her` 升到第 4 版、`state.write` 一律写第 4 版。`memory.write` 的载荷不收没列出的字段，ABI 8 以下的核心会把带这四样的记忆正文当成 `bad_body` 扣着、每次再要也一样（`myriad-nodes/src/later_field_tests.rs`）；`on_mind` 它不认识这一种，连桩也整批拒收（`Row::check` 查 `state_audience`，在看正文之前）；第 4 版的 `state.write` 它当成 `no_shape` 永远扣下。所以按「日志多了旧核心拒收或扣下的行就升 ABI」升到 8：`nodes.wire_send` 只把这些行发给 hello 列了 `log8` 的一端（`peerAbi` 小于 8 时整批回 `tooOld`，什么都不发：一批里只要有一行要 8，整批都等）；不带这四样的 `memory.write` 照旧发给任何一端（经 `memory.ends_compare` 写的每条都带 `wordsAt`，所以都要 8）。本核心写的 `state.write` 都是第 4 版，所以 ABI 8 以下的一端收不到有 `state.write` 的那几批。ABI 8 的核心读写 `myriad.her` 第 4 版（见「同步格式」）。）ABI 7（2026-11-30 起：`segment.line` 多了可选的 `passed`（这句里哪几段是伙伴转来的别人的话，见下「载荷」的表）。`segment.line` 的载荷不收没列出的字段，ABI 7 以下的核心会把带 `passed` 的那一句正文当成 `bad_body` 扣着，所以按「日志多了旧核心拒收的行就升 ABI」升到 7：`nodes.wire_send` 只把带 `passed` 的一句发给 hello 列了 `log7` 的一端（`peerAbi` 小于 7 时回 `tooOld`），不带的照旧，字节不变。各端都钉上、都报出 `log7` 之前，宿主写这一句时不带 `passed`）。ABI 6（2026-11-22 起：卡片的回答多了可选的 `effects`（得失）、`undo`（能不能撤回）、`icon`（图名），卡多了可选的 `idle`（没人回答会怎样）。这几样虽然是可选字段，但卡的每一层都不收没列出的字段，所以 ABI 6 以下的核心（ABI 5 读卡和 4 一样）会把带这几样的整张卡拒收，连同那一批行；按「日志多了旧核心拒收的行就升 ABI」的规矩升到 6。`nodes.wire_send` 只把它们发给 hello 列了 `log6` 的一端（`peerAbi` 小于 6 时回 `tooOld`），不带这几样的卡照旧发给 `log4` 的一端，字节不变。各端都钉上、都报出 `log6` 之前，宿主不写带这几样的卡，或把它写成 `local`）。ABI 5（2026-11-20 起：`lease.move` 去掉了接管 `takeover` 和 `now`、`holderLastSeen`、`holderPlace`、`ownerPlace`、`stopAfter`，日志的行和 ABI 4 一样，所以契约的 `log5` 只是报版本，没有哪一行等它）。ABI 4（2026-11-12 起：日志多了卡片的两种行 `card.version`、`card.answered`，`segment.line` 多了可选的 `card`。ABI 4 以下的核心不认这两种行，并且会把带 `card` 的消息正文当成 `bad_body` 一直扣着，所以这三样只发给 hello 列了 `log4` 的一端（`nodes.wire_send` 遇到它们而 `peerAbi` 小于 4 时，回 `tooOld`）。各端都钉上、都报出 `log4` 之前，宿主把卡片行和带卡的消息都写成 `local`，之后再补发一次。见「卡片」一节）。ABI 3（2026-11-11 起：日志多了作者 `rule` 和种类 `node.standing`，ABI 3 以下的核心整批拒收，所以只发给 hello 列了 `log3` 的一端；`nodes.pick` 的节点多了可选的 `standing`。各端都钉上、都报出 `log3` 之前，宿主把这两种行都写成 `local`，不发出去，旧的行字节不变。2026-11-12 起 `node.standing` 多了可选的 `state`（任务现在在哪一步，`working`、`waiting_owner`、`finished`、`stuck`、`waiting_checks`、`waiting_program`、`waiting_session`、`quiet` 之一，给各端用自己的话说）：钉在这以前的 ABI 3 核心会拒收带它的行，而这时还没有哪一端发出过 shared 的 `node.standing`，所以不升 ABI，只要求先钉核心、再钉原生、最后站点）。ABI 2（2026-10-31 起：`nodes.fold`、`nodes.wire_send` 的 `ledger` 必填，`nodes.wire_send` 的 `peerAbi` 必填；并入、拆出的行必须在信封里带 `to`（拆出还要 `takes`），没有的拒收；撤回带它够到的别的节点的行（`takes`）；`nodes.fold` 的 `forgets` 改叫 `reached`，只给调用方自己清理、不写成行；`log.admit`、`log.answer` 的 `holder` 必填；钉第 1 版的端照 `crates/conformance/v1/nodes`、`v1/log` 对照）。

`shared/her_link_contract.json` 的 `capabilities` 给 2 起的每一级 ABI 列一个 `logN`（现在是 `log2` 到 `log8`）：各端只报契约里有的能力，对端也会丢掉不认识的，契约漏了哪一级，就没有哪两端能谈成它。升 ABI 时同步补上，`every_log_capability_the_contract_lists_is_an_abi_this_core_reads` 会查。

`meta.version` 返回 `abi`（`ABI_VERSION`）、`upstreamCommit`（构建时的 `MYRIAD_CORE_UPSTREAM_COMMIT`，没设为 `unknown`）和全部调用名。调用表在 `src/calls.rs` 的 `CALLS`。

## 加一个调用

0. 规则还在站点后端（Myriad 的 `backend/`）的，先搬进纯 crate（只挪不改，后端改为 re-export 或薄包装，现有测试证明行为不变），再登记调用。回想的算术（`myriad_agent_rules::memory`）、聊天日记的门槛（`myriad_merope::diary`）、她的作息（`timing::*_at`）、聊天记录的文本（`chat_history`）就是这样进来的。
1. 在 `src/calls/` 里它所属领域的模块（心情、说话、她自己的生活、作息、体征、说话习惯、海龟汤、连载、先开口、换装……）写调用函数，再按名字的字典序登记进 `src/calls.rs` 的 `CALLS`。函数只做 JSON 与 crate 类型之间的转换，规则本身留在原 crate。
2. 在 `src/tests.rs` 或 `src/tests/` 的领域模块里写一组往返测试：经 C 入口的输出要和直接调 crate 函数逐字节（浮点逐位）相同。再把名字登记进该模块的 `TESTED`（或 `every_call_is_tested_and_version_lists_them` 的列表），漏登记会失败。
   - 规则本身的输出要确定：同一输入在任何平台、任何一次运行都得出同一结果。按 `HashMap` 的遍历顺序决定先后的地方要补一个确定的次序（例如 `contrast::overused` 的同分按片段本身排）。
3. 改了已有调用的输入或输出形状、或删掉调用，要加 `ABI_VERSION`。只是新增调用或可选字段则不必。
4. `cargo test -p myriad-core-ffi`，`cargo clippy -p myriad-core-ffi --all-targets -- -D warnings`。

## 同步（`sync.*`）

她的数据跨端时的格式只有 `myriad-persona-sync` 里的 Rust 类型这一份定义。平台把自己的记录拼成粗实体交给 `sync.canonicalize`，拿回实体和它的规范字节；存的、发的、比对的都是这份字节。`crates/myriad-persona-sync/fixtures/` 是黄金文件：每类实体一份、一份完整的信封、一组比对（`compare/local.json`、`remote.json` → `comparison.json`）、一个 rig 包（atlas 字节是 `atlas-pixels`）。别的平台按钉住的提交复制这些文件，经 C 入口逐字节比对。故意改格式时用 `MYRIAD_SYNC_BLESS=1 cargo test -p myriad-persona-sync` 重写它们。

| 调用 | 输入 → 输出 |
| --- | --- |
| `sync.affect_fold` | `{anchor, events:[变化], upto}` → `{anchor}`：把 `upto`（含）以前的变化折进锚点，锚点停在最后一条之后并记下它（`throughEvent`）；只有站点写锚点 |
| `sync.affect_replay` | `{anchor, events:[变化], now, baselineNow}` → `{affect}`：她对站长现在的心情 |
| `sync.archive_key` | `{passphrase, kdf}` → `{key}`：按文件头里的 argon2id 代价从口令（NFC）派生密钥 |
| `sync.archive_open` | `{start}`（文件开头，base64）→ `{header, offset}`；或 `{key, header, index, last, data}`（一块密文）→ `{data}`：除最后一块外每块恰好 `chunkBytes` + 16 字节 |
| `sync.archive_part` | `{part}` → `{head}`；或 `{bytes, holder?}` → `{part, headBytes}`（不够一个头时 `{part: null}`）；读到家页的头（`home`）时 `holder` 必须是 `pc`，否则 `bad_input` |
| `sync.archive_seal` | `{salt, noncePrefix, fields}`（16、19 字节随机数，base64；`fields` 有家页时给 `home: true`）→ `{header, line}`；或 `{key, header, index, last, data}`（一块明文）→ `{sealed}` |
| `sync.canonicalize` | `{entities:[粗实体]}` → `{entities:[{entity, canonical}]}`；`digest` 可留空，写了就必须对 |
| `sync.check_rev` | `{rev, now}` → `{accepted, aheadMs, maxAheadMs}`：`now` 是站点的时间，`rev` 超前它 5 分钟以上就不收 |
| `sync.compare` | `{local:[实体], remote:[实体]}` → 比对结果（各字段、各类的相同／只在一端／两端不同，`sameName`、`needsSubject`，`unreadablePictures` 两端各自读不到的图） |
| `sync.is_empty` | `{persona, memories, diary, affectEvents}` → `{empty}` |
| `sync.hlc_next` | `{last?, now, node}` → `{rev}` |
| `sync.hlc_observe` | `{last?, seen, now, node}` → `{last}` |
| `sync.legacy_rev` | `{updatedAt, origin?}` → `{rev}`（没有修订的旧行现算） |
| `sync.manifest` | `{envelopes, logs?, holder?}` → `{manifest}`：每类实体、向量、文件的条数和 digest，与读的顺序无关；给了日志页（`logs`）时多一项 `log`：每一行按 id 一条，连同它的载荷，没有日志页时清单和以前逐字节相同。有日志页就必须给 `holder`（这份文件给谁，伙伴的文件是 `{pc, owner}`），它不能存的受众的页拒收 |
| `sync.on_mind_now` | `{minds:[{id, body}]}`（这一端持有的、`live` 的心里挂着的事，每个 id 最多一件）→ `{id}`：两件都在时是哪一件（`since` 晚的，再 `thoughtAt` 晚的，再关于站长的），给的是空的就是 `null`；id 和正文对不上、同一个 id 两件都拒收，出错不复述收到的值 |
| `sync.persona_diff` | `{before, after, revs, legacyRev, rev, origin, reason?}` → `{changed, revs, history}`：人设一次写入逐字段比（字段没了算 `null`），变了的字段记成这次的 `{rev, origin}`，被换掉的旧值连同它原来的 rev 进 `history`（原来就没值的不进）；没有 rev 的旧字段按 `legacyRev`、`site` 算；`reason` 默认 `edit` |
| `sync.rig_package_id` | `{atlas: base64, manifest}` → `{id}` |

格式里几条平台要照做的规矩：

- **第 2 版的几类只在搬家和导出时出现。** `conversation`（站长的一场私聊连同每一句，含「没听完」标记和句子里的站点图片）、`proactive_line`、`intention`、`owner_state`、`pace`、`present`、`wearing`、`field_history` 是第 2 版加的。第 3 版加了 `speech_said`（她对站长说过的话那本账，私聊里的每一句，叫到的和没叫到的；群里说的不出那一端）。后来加的 `undertone`（她的底色：主机每晚只从她自己的日子算一次的那条记录，只有数和日期，见 `myriad_merope::undertone`）没升版本：站点同步的 hello 报的就是这个版本号，只读到第 3 版的 Mac 见到更高的会整个停止同步。不认识它的旧端只拒收带着它的东西（她有了底色以后的搬家和导出、它在日志里的行），所以靠部署顺序：各端先升到认识它的核心，主机再写。第 2 版的信封里不该有 `speech_said`，有就拒收，所以以前导出的文件照样能导回来。只读第 2 版的旧端遇到第 3 版，在版本检查就明确拒绝（文件头和信封都写着版本），不会读到一半才因为不认识这一类而失败。
- **第 4 版（2026-12-15 起）。** 加了：记忆的 `when`（它什么时候该被想起，最多 3 条、每条最多 60 字，和日志 `memory.write` 的 `when` 一样）、`happened`（它说的事什么时候发生，`{from, to?, about?}`，和节点条目的 `happened` 同一个类型 `myriad_merope::happened::Happened`；不是什么时候说的，也不是节点的 `since`）、`refs`（它靠的原话，`<种类>:<id>`，写的那一端自己的 id，比如 `message:<id>`；不收 `memory:`；规范形排序去重，最多 64 条）、`wordsAt`（正文和种类上次改的时刻，微秒，2026-12-21 起；没有就按实体的修订算）；新的一类 `on_mind`（她心里挂着的那一件事，规则在 `myriad_merope::on_mind`；id 由受众定：她自己的事是 `own`（正文没有 `about`，在 `own:`），关于站长的是 `owner`（正文 `about: "owner"`，在 `personal:<伙伴>`），id 和 `about` 对不上拒收，关于别人的不出端；每个受众里只有自己那一个对象，只持有一个受众的一端折叠出来也是对的。状态 `live` 或 `deleted`：心里没事是常态，清空也要能同步。最多一件由写的一侧保证：写新的那件时，同时把另一个 id 那件写成 `deleted`。两个都是 `live` 时（另一端的删除还没到，或两端各写了一件），按 `entity::on_mind_now`（FFI `sync.on_mind_now`）定是哪一件：`since` 晚的，一样就 `thoughtAt` 晚的，再一样就关于站长的那件；各端只凭正文就定得一样。合并（`sync.merge_plan`）只留一件 `live`：有主体时取主体那边的，否则两边一起按同一规则取，宿主那边另一个 id 还 `live` 的写成 `deleted`。时间是 Unix 微秒）。四个字段没有内容就不写。写的只有一个版本：`FORMAT_VERSION` 是 4，导出文件头、信封、`state.write` 的 `format`、站点同步的 hello 一律写 4，新字段有内容就写。读的一侧收 2、3、4（`READ_FORMAT_VERSIONS`）；第 2、3 版的信封里出现 `on_mind` 或带这四个字段的记忆就拒收；第 3 版的东西读进来再写出去就是合法的第 4 版。导出文件里某一页的版本比文件头高，封文件时和打开时都拒收。只读到第 3 版的旧端见到第 4 版，在版本检查就明确拒绝：文件头、信封都写着 4，站点 hello 报 4 时只读到 3 的 Mac 整个停止同步（Mac `SiteSyncClient.swift` 的 hello 检查）。首次比对的 pull 只发前 13 类（`Kind::COMPARED`），`sync.compare` 也只读它们。
- **导出文件 `myriad.her-archive`。** 第一行是明文头（规范 JSON），之后是分块的 XChaCha20-Poly1305：nonce 为头里的 19 字节前缀 + 块序号（u32 大端）+ 最后一块标记，头这一行是每块的附加数据。截断、换块、改头都打不开，口令错和文件坏说的是同一句话。流里依次是信封页、日志页（只在第 2 版）、它们引用的文件（rig 是 `manifest.json` 加 `atlas.png`）、清单。导出文件总是加密。盐和 nonce 前缀由调用方从系统随机源取来传入，核心不读随机数。黄金文件在 `fixtures/archive/`。
- **文件头里的伙伴（第 2 版文件）。** 有 id 的一端写的有日志页的文件，头里必须带 `partner`：写文件那一端的伙伴 id（字符串，`sync.archive_seal` 的 `fields.partner`；只有第 2 版能带，第 1 版头里有它就拒绝）；还是 `local-owner` 的一端不带。核心查得到的那部分它自己查（封文件和打开文件都查，`check_page_partner`）：`personal:<伙伴 id>` 的页只能在头里就是那个 id 的文件里，头里写了伙伴的文件里没有 `personal:local-owner` 的页。一个文件里只有她自己受众（`own:`）的页时核心看不出写文件的一端有没有 id，要宿主自己照这条写。导入的一端先读头，用它问 `partner.file`：是这一端的 id 就收；这一端空着、从没连过，就认它；头里没有 `partner` 的旧文件只有这样的一端能照原样收；别的一律拒绝。收的时候 `nodes.wire_take` 的 `holder.owner` 就是回答的 `id`。它是 id，不是凭据，谁看过头都能抄：头里的 id 只防拿错（错的文件、错的 Mac），不认证任何人，所以文件不改变一端已有的 id：只有空的、从没连过的一端才认文件的 id。
- **两边都有的记忆怎么合**（`sync.merge_plan`，`myriad-persona-sync` 的 `merge/memory.rs`，2026-12-21 起）。不按整条的修订定：一条记忆被想起、被收取都会推修订，不等于话改了。正文、种类和找回的词一组，取改字时刻（`wordsAt`，没有就用修订的时钟）晚的一边，正文相同或时刻相同时宿主的站着；对方的时刻夹到这次合并的时刻，超前 5 分钟以上的不许赢，记进 `dropped`（`ahead`）。依据、引用、发生日只补宿主没有的；线索两边合起来；重要度、谁说的、来源、创建时刻留宿主的。在用还是退役跟正文赢的一边；另一边有原因的退役晚于那次改字时也退役（已知限制：两边的记录里都没有恢复是什么时候，所以赢的一边就算是在那次退役之后才恢复的，合完还是退役；日志里的 `memory.restore` 不受影响；反过来，正文相同、两边都没写过 `wordsAt` 时，只能拿修订的时钟比，对方退役以后宿主只是想起过它，合完就是在用：分不出想起过和恢复过，两种里取不丢东西的一种）；对方淡出的（`faded`）不传给宿主。只有对方有的照带，只有一种不带：淡出了、而且最早是宿主写的（`dropped`，`faded`）。取了对方正文的一条 `from` 是 `other`（它的向量可以用），只是合在一起的是空。合好的 `wordsAt` 只取某一边写明过的（不拿修订冒充：只被想起过的会被当成那时改了字）：正文跟哪边就是哪边的，正文相同取两边写明的里较早的，都没写就不带；修订和改字时刻都不晚于这次合并；和宿主原来一样的一个字节不动。`supersededBy` 照站着的一边原样留，取代它的那条没有一起来也不清：指向一条不在的记忆读作「收回了但不确定」，清空了反倒成了确定的收回，还断了「忘掉」沿着往回找的链。
- **日志页（第 2 版文件）。** 她的节点和节点日志进导出文件，用的是端和端之间同样的一批：一个受众的行和它们的载荷 `{audience, rows, payloads?}`（`nodes.wire_send` 的一批，`log.rows` 帧的正文），规范 JSON，段的头是 `{"part": "log", "bytes": n}`。有日志页的文件头写 `version: 2`（`sync.archive_seal` 的 `fields` 给 `logs: true`）；没有的照旧写第 1 版，只读第 1 版的一端照样打开。这一层只查页的外形（规范 JSON、同一个受众、整份文件里每行 id 只出现一次、每个载荷都有本页的行指向它）；写第 1 版头的文件里放日志页，封装时就拒绝（`Sealer::part`），读的一端也照样拒收。写文件时清单按读文件的一端（`holder`）查每页的受众，所以给伙伴的文件里不会有群的日志或别人的私聊；页里的行和 body 应当就是给这一端的 `nodes.wire_send` 的输出。导入的一端把每一页当作从文件来源那一端收到的一批，经 `nodes.wire_take` 做所有检查（受众、桩、载荷），再合并。所以站点导入时不用再拒收节点，Mac 专属附件里的节点和节点日志可以搬进来（见「她的节点」›「在端之间」）。家留着的节点在日志页里只有桩，它的整行另放在家页里（`{"part": "home"}`，只给伙伴的电脑，见「她的日志」›「家自己的备份」）。 家页只在头写了 `home: true` 的文件里（`fields` 给 `home: true`，只能是第 2 版），表示这份文件是给伙伴的电脑的：只有伙伴的电脑打开它，`archive::open`、`check_parts` 的 `for_pc` 不为真就整份拒绝（站点、服务端打不开），`sync.archive_part` 读家页的头要 `holder` 是 `pc`；头没写 `home` 的文件里有家页、或头写了却没有家页，都拒收，写的时候 `Sealer::part` 也拒绝。

- **不透明的人设键。** 人设里本端不认识的键（站点的 `displayName`、`draftSource`，以及以后别的端加的键）是 `opaque` 类：原样存下，原样传回（值和 `rev` 都不动），按单值合并。比对不列它们：不用这个键的一端谈不上和别人不同。
- **读不到的图。** 立绘、贴纸、贴纸头像的位置上要么是图片资产，要么是 `{"unreadable": true}`：这一端有这张图，但读不出来（外链失效、文件没了）。没有可拉的文件，界面照比对里的 `unreadablePictures` 提示「站点上有张图读不到」。站点上外链的图（`http`/`https`）在第一次被设备读到时，经出站守卫下载、存进站点的媒体库，她的人设、衣柜立绘、贴纸头像和贴纸改指向这份副本；之后外链失效也不影响。下载失败的地址 10 分钟后再试，这期间带标记。rig 以某个地址为母图时，那个地址保留不改，图从副本读。图按字节的 sha256 跨端，换地址不改变跨端的任何内容。
- **人设的字段修订与历史。** 每个人设字段各有自己的 `{rev, origin}`：站点存在 `agent_persona.field_revs`，每次经站点编辑人设都用 `sync.persona_diff` 比一遍，变了的字段拿到这次的 rev，被换掉的值进 `agent_persona_field_history`（每个字段最多留 50 条），站长可以在「人格」各项、名字、时区与外观设定（`visual.*`）旁边的「历史」里看并换回，换回也只是一次新的编辑。pull 的 persona 里每个字段的 `rev` 是它自己的（没编辑过的按行的 `updated_at` 现算），被清空的字段以 `null` 带着它的 rev 下行，整个 persona 的 `rev` 是其中最新的。贴纸头像按图片字节算，换地址不算编辑，仍用行的 rev、不进历史。
- **她的时区。** 人设字段 `zone` 是 IANA 名（`Asia/Shanghai`），或空（`null`）：没设时各端用自己的时区（站点是进程的 `TZ`）。规范化时去掉首尾空白，空串记为 `null`。站点存在 `agent_persona.zone`，核心调用里的 `zone` 参数就该传它（没设时传本机时区）。
- **心情按变化重放。** 每次心情变化记一条 `affect_event`：`at`（这次写入盖的时刻）、`baseline`（这次之前她往哪里回落）、`impulse`（`{"appraisal":{emotion, arousal, scale}}`、`{"music":{listenedSeconds}}` 或 `"none"`：只是又过了一会儿）。重放：从锚点出发，按 `(at, id)` 逐条先按整秒数回落到这一条的 `at`，再施加冲量，四个值夹到 0–100；最后回落到 `now`。锚点及以前的变化已经在锚点里，不再施加。变化可以只给 `{id, at, baseline, impulse}`，事件 body 加上 id 也行（别的字段不读）。站点记下的变化与站点自己读出的心情逐位相同。站点每天折一次：站长的变化留 14 天、别人的 30 天，更早的折进锚点后删掉；这是站点的维护，她住在设备上（主机是设备）时也照常进行。收到比锚点还早的变化（在它的时刻被折进锚点之后才到）时，收的一端把 `at` 改成锚点的时刻并标 `late`，再保存。
- **取代边。** 记忆被别的记忆取代（`superseded`，以及 `changed_mind`、`forgiven` 等换成新行的退役）时，旧行的 `supersededBy` 写新行的 id，与退役同一次写入；多条旧行可以指向同一条新行，新内容已经有别的行在说时指向那一行，只是收回、没有新行时为空。`faded` 等没有新行的退役不写边。
- **没有停用时间的旧记忆（R9）。** 一端有些记忆只记了「已停用」、没记什么时候：上线时按退役处理，`invalidAt` 取这条记录最后一次写入的时间，`invalidReason` 可空。格式照常接受（`retired` 当且仅当有 `invalidAt`，不要求晚于 `validFrom` 或 `createdAt`）；这条换算由那一端在拼粗实体时做，核心不猜。
- **在穿哪一套各端各自。** `visual.activeOutfitId` 与 `visual.activeFullBodyOutfitId` 不是人设字段（Q12、R6）：站点不发，别的端也不要发；衣柜本身照常同步。
- **资产按内容 id 比对。** `sync.compare` 只看 rig、立绘、贴纸、贴纸头像的内容 id（rig 的包 id、图片字节的 sha256）；两端写的 `bytes`、`mediaType` 不同不算不同（R8）。
- **体征不带群。** `vitals_day` 的 `groups` 只有每个群的计数，规范化时去掉群的标识并按计数排序。
- **时钟超前。** 站点不收超前它 5 分钟以上的 `rev`，回 409 `clock_ahead`（带 `serverTime`、`aheadMs`、`maxAheadMs`）。设备的请求头 `X-Sync-Clock` 带「下一次写会拿到的 rev」（`sync.hlc_next` 算出、不落盘），`hello` 与 `role` 必带；以后的 push 里每个实体和每个人设字段的 `rev` 都按同一规则查，有一个超前就整批不收，什么都不写、也不吸收进站点的时钟。设备收到 `clock_ahead`：停止同步并告诉用户时钟不对，outbox 留着（暂存）；时钟改对后，把时钟退回到最近一次从站点看到的 rev，按 outbox 顺序用 `sync.hlc_next` 给每条待推的写重新打 rev，再推。推之前可以用 `sync.check_rev` 按 `hello` 给的 `serverTime` 加上经过的时间自查。
- **站点自己的时钟。** 站点只有一个时钟：宿主机时间加上量出的可信偏差（后端 `crate::clock`；SQL 里的时间也由它作参数传入）。每个进程（web、persona、federation）启动时立刻量一次宿主机时钟偏了多少，失败了一分钟内重试并逐步拉长，之后每 15 分钟一次；SNTP，UDP 123 不通时用 HTTPS 的 `Date`（有出站代理时经代理）。可信（HTTPS，或至少两个 SNTP 服务器相差不到 1 秒）、不超过 45 分钟、偏差不超过 3 小时时就按它校准，否则用宿主机时间并在日志里写明原因。校准后的时间只增不减：偏差变小或校准结束时慢下来追平，不往回跳。`hello`、`clock_ahead` 和站长的设备列表都带 `serverClock`：`{checkedAt, offsetMs, source, trusted, thresholdMs, maxCorrectionMs, wrong, corrected}`，检查关掉或还没跑过时是 `null`。`offsetMs` 是宿主机时钟减去真实时间（毫秒，负数是宿主机慢），什么都没答上时为 `null`（无法检查，不算偏差）；`checkedAt` 是站点时钟、自 epoch 的毫秒；`source` 是 `sntp`、`https` 或 `null`；`wrong` 是宿主机偏差超过 `thresholdMs`；`corrected` 是站点时钟现在按这次测量校准。超前检查、`hello` 和 `clock_ahead` 的 `serverTime` 都是站点时钟；`serverTimeSource` 说它来自哪：`clock`（未校准，即宿主机时间）、`sntp` 或 `https`。上限 5 分钟不变，真超前的设备照样被拒。设备据此分清是哪一端不准：没有 `corrected` 而且 `wrong` 时是站点的时钟不对，设备不要去改自己的。

## 她的日志（`log.*`、`lease.*`）

多端的做法：每个主机核心（每一台电脑、服务端）各存一份她的只追加日志，任何时刻只有一个她在想。各端交换版本向量、互发对方缺的行，收到的先检查、再取并集；她现在是什么样，由同一套规则从日志折叠出来。规则全在 `crates/myriad-persona-log`。它只用 `myriad-persona-sync` 的时钟（`hlc`）和规范字节，不并进那个 crate：快照同步和第一次见面的合并是另一套模型，以后只留给第一次见面，分开放，哪天删掉它不牵连日志。

一行的信封（`Row`，规范 JSON，字段名 camelCase）：

| 字段 | 意思 |
| --- | --- |
| `version` | 行的格式版本，现在是 1；读得懂更旧的，更新的拒收 |
| `id` | 全局唯一，去重按它 |
| `origin` | 写它的那一端，就是时钟的节点名：`site`、`dev_…`、`loc_…` |
| `author` | `owner`（主人说的、设的、批准和撤回的、让她忘掉的）、`her`（她的想法、看法、心情、开口、整理）或 `rule`（规则写的：一端按固定规则、不调模型，把设备报来的事落到节点上，比如编程会话开始了、问了你、做完了；只能是关于节点、只往上加的行（不忘掉、不撤回），信封里不点名别的节点（没有 `to`、`takes`，不写并入、拆出：忘掉顺着信封走，不看是谁写的），任何一端都能写，ABI 3 起） |
| `epoch` | 只有 `her` 的行有：写的那一端当时持有的执笔权 epoch，那一端还没见过任何执笔权时是 0；`owner` 和 `rule` 的行没有 |
| `dseq` | 只有 `shared` 的行有：这一端在这个受众里第几条共享的行，从 1 起、不跳号。按「端 × 受众」计数：各端保存的受众不一样（群的日志只在服务端），整端一个计数会在别的端留下永远补不上的洞 |
| `hlc` | 写的时候的时钟，节点必须是 `origin` |
| `audience` | `personal:<主人>`、`own:`、`group:<群>` |
| `subject` | 关于谁；`own:` 里没有，`personal:` 里只能是其中的人 |
| `object` | 关于哪个对象：`<类型>:<id>`，例如 `node:…`、`memory:…`、`persona:<字段>` |
| `kind` | 允许清单里的一种（`kinds.rs`）：不在清单里的拒收，新种类不会悄悄出机 |
| `payload` | `{ref, key?}`：内容在哪、用哪把钥匙封的。内容本身永远不进信封 |
| `replicate` | `shared` 或 `local`：`local` 的行不占 `dseq`，永远不编给别的端 |
| `forgotten` | 桩：载荷没了，位置（`id`、`origin`、`dseq`）还在 |
| `to` | 只有并入（`node.absorbed`）和拆出（`node.split_off`）的行有：另一个节点（`node:<id>`），并进的那个或拆出来的那一块。写在信封里，桩也留着它 |
| `takes` | 只有拆出的行有：拆到 `to` 去的段（行 id，排好序、不重复，最多 64 个） |

几条各端要照做的规矩：

- **合并是并集。** 同一个 `id` 只算一次；桩赢过它原来的那一行；同一个 `id` 内容不同、或同一受众里同一端的同一个 `dseq` 被两行占了，都是格式被写坏了，留下已有的、报 `conflicts`。`log.merge` 的 `stubbed` 是本端变成桩的行：删它们的载荷。
- **收一批行**（`log.admit`）：有一行的时钟超前本端 5 分钟以上，整批不收、什么都不吸收（`clockAhead`）；其余每行单独判：信封不完整、`local`、对象换了受众、主体不在群里的拒收并计数。对象原来在哪个受众由调用方传 `known`，群成员传 `members`（不传就不查）。同一端她的行在同一个受众里，epoch 沿它自己的顺序只增不减：比本端在这个受众里已收的那一端最高 epoch 低的拒收（`epoch_back`）；已收的最高 epoch 由调用方按 `{受众: {端: epoch}}` 传 `epochs`，回答里带收下这一批之后的。按受众判，是因为各受众分开计数、分开发，一端单机时期的行可能在它另一个受众后来的行之后才到。账上的对象收成桩，版本向量照样补齐。
- **忘掉是吸收的。** `forget` 行的 `object` 是被忘掉的对象，或 `subject:<id>`（这个受众里关于这个人的全部），或 `row:<行 id>`（只忘这一行，对象的其余照旧：一段对话里删掉一句）；它自己没有载荷，也永远不会被忘掉。账只有受众、目标和时间（`Entry`），没有一个字的内容。不管 `forget` 排在对象的行之前还是之后、从哪一端先到，被忘掉的对象都折叠成只剩 `forgotten: true`。`log.answer` 永远先发 `forget` 行。
- **撤回同步**（`retract`，伙伴 2026-10-30 按推荐默认定）。原则：撤回和忘掉一样，只是家里什么都留着。伙伴在哪一端按撤回，那一端就写两行：shared 的 `retract`（伙伴写的，对象是一个节点 `node:<id>`，没有载荷，永远不会被忘掉，让每一端都知道；`takes` 列出这一端此刻的折叠放在这个节点里的、别的节点的行：并进它的节点的行、拆到它的段和条目、它 `lineage` 里的那一行拆出或并入，排好序，一行最多 256 个，多了就写几行撤回，`nodes.retract` 给出这几份清单），和 local 的 `retract.home`（同样的对象和时钟，不占 `dseq`，永远不出机，说明这一端是家）。两行最好在同一个事务里写，都过一次 `log.ledger` 记进这一端的账。**只有自己写了 `retract.home` 的一端是家。** `local` 的行从来不会从别的端来（`log.admit` 拒收 `local`），所以别的端发来的撤回，哪怕行上写的 `origin` 是这一端（坏掉的端，或这一端丢了日志以后又收回自己写的那一行），在这里也只是忘掉。同一个节点在两端都撤回过（各自离线时按的），两端都是家，各自留着自己手里有的，没有哪个时钟决定谁是家（伙伴 2026-10-30 定：「两台都留」）。别的每一端都把撤回当作忘掉这个节点：行变成桩、body 删掉，之后再到的这个节点的行（别的端同时写的、离线回来的）也只收成桩，所以推不回去；不认识的端写的撤回也照收，在每一端都等于忘掉（安全的方向）。账里撤回是 `{kind: "retract", homes}`（`homes` 是写过撤回的各端，排好序，只作记录），家是 `{kind: "home"}`。**家从不因为桩丢 body**：`log.merge` 在家里不让桩换掉手里完整的行，反过来完整的行到了就补上手里的桩（`filled`，存它的 body），所以同样的行不管按什么顺序到家，结果都一样，家导入任何导出文件（连它自己的）也不丢东西；某一端已经删了的 body，只要还有一端或一份导出完整地留着，到了家就补上（伙伴 2026-10-30 定：「补回来」）。别的端写的、在那一端知道撤回时还没到任何一个家的那一行，那一端照忘掉的样子删掉，哪里都不留（伙伴 2026-10-30 定：「当作忘掉」）。`local` 的行只在写它的那一端，撤回从来不删它。**一条规则**：一行有忘掉够到就变成桩；有撤回够到、而没有这一端的家够到，也变成桩；否则留着（`local` 行在写它的一端也留着）。`log.admit`、`log.merge`、两个折叠、`wire_*` 都按这一条；发给别的端时哪一端都不是家，所以被撤回的节点的行从每一端发出去都只是桩，家也一样：它的 body 不离开家，连导出文件也不带。撤回是单向的，和忘掉一样；再同步回来要伙伴另写一行，核心还没有这一行。撤回以后家里这个节点的新行，写的一端应当写成 `local`；写成 shared 的也只会作为桩离开家。
- **撤回够到什么，写在撤回自己身上**（协调人 2026-10-31 定，伙伴回来可以改）。一行撤回够到它的节点自己的每一行（对象就是这个节点的行，不管时钟早晚，所以离线时别的端在这个节点上写的也算：「当作忘掉」），再加上它 `takes` 列出的行；别的都不够到，撤回从不顺着并入、拆出去够。所以撤回以后才并进它的节点、才拆到它的段，都不够到：它们的行留着 body，照常折进这个节点，而不是家的一端这个节点只显示 `retracted`，所以看不到、body 还在。撤回时这一端不知道的、别的端写在并进它的节点上的行，也不够到。每一端从同一行撤回读出同一个结果，不管行按什么顺序到。清单按写撤回那一端的折叠算，所以 body 没到、折叠没认的并入，不让撤回够到并进来的节点（那个节点在那一端还单独显示着）。
- **节点的别的名字在信封里，只给忘掉用。** 一行忘掉只点名一个节点，但它也够到并进这个节点的每个节点（一路并下去）和拆到这个节点的段；被忘掉的节点自己原来的段，拆走了的也跟着走（和折叠一样）。哪些是这样，写在并入、拆出那一行的信封里（`to`、`takes`），桩也留着，账里也各有一项（`{kind: "into", to}`、`{kind: "split", to, takes}`），所以每一端都从自己的日志算出同样的结果，只给了部分日志的调用靠账也知道。**并入、拆出永远算数，不看时钟，够到的只会变多**：不管行按什么顺序到，每一端都一样（一端先撤回一个节点，另一端后来把别的节点并进它、再忘掉它，两种到达顺序结果一样）。一个节点并进了两处，两处的忘掉都够到它；一段被拆了又拆、或同时拆到两处，它到过的每一处的忘掉都够到它（宁可多拿）。折叠里显示哪一次并入（先写的那一次：先比时钟，再比端）只是显示。**名字只从信封来**：每一行并入、拆出都必须在信封里写 `to`（拆出还要写 `takes`），没有的行哪一端都拒收（`log.canonical`、`log.admit` 的信封检查）；它的名字照信封记，不管 body 是什么、到没到、读不读得通、被扣下没有；折叠对 body 的检查（`bad_body`、`not_minted`、`together`、`kind_fixed` 这些）只管显示：折叠跳过的那一行照样让忘掉够到它说的节点。**上线**：一行带 `to`、`takes`，ABI 1 的核心就整批拒收这一批，也读不懂撤回。所以 `nodes.wire_send` 要给对方的 `peerAbi`（对方的 hello 列了 `log3` 就是 3，列了 `log2` 就是 2，否则是 1）：对方是 1、而要发的行里有带 `to` 或 `takes` 的，或有撤回，就什么都不发（`{batches: [], tooOld: true}`），等对方换钉住的提交；站点在钉到这一版以前从没写过 `node.*` 的行。所以这时连忘掉也发不过去：对方是 1、这个受众里还有没发的并入、拆出或撤回的行时，同一批里的 `forget` 也一起等着，直到对方升级（`tooOld` 是整个受众的回答）。**她住的那台 Mac 怎么知道站点的 ABI**：它在 host 角色的连接上，那里的 `welcome` 带上站点自己的 `capabilities`（站点的核心是 ABI 2 或以后就列 `log2`，协议见 `shared/her_link_contract.json`）；站点还没这么做以前，那台 Mac 只能给 `peerAbi` 1，一直收到 `tooOld`。所以站点在打开 her_log 的中继以前要先在那个 `welcome` 里带上 `capabilities`。导出文件的页不看 `peerAbi`：文件的页永远是 ABI 2 的形状（作者 `rule` 和 `node.standing` 的行在各端报出 `log3` 以前只写成 `local`，不进日志页；撤回节点的家页会带上它自己的 local 行，这样的文件在 ABI 2 的核心上导入时那一页会被拒。改成 shared 的那一步要同时给文件加版本），只有钉到这一版的一端读得了。**桩照样定位置**：一行并入或拆出成了桩（撤回列出了它），在每一端的折叠里照样按信封把节点、段放到它说的地方（`to`、`takes`），只是没有来历的那一行（body 已经没了）。所以别的端上，没被列出、还留着 body 的段跟着并入落在被撤回的节点里，不显示；不会退回原来的节点。条目和来历的线也一样：并进别的端被撤回的节点的条目不显示，指向它的来历（并入、拆出、离开）不加在它的记号上。**被撤回或忘掉的节点的拆分照样移动它说的段**：别的端上被撤回的节点不折叠，但它的 `node.split_off` 照样把段移到拆出去的部分，那个部分没被撤回就照样显示它们（Q 拆出 B、B 又拆出 Z、B 被撤回：Z 留着它的段）。桩照信封移；完整的一行照它的 body 移，和它的节点折叠时查的一样（标签不合、body 读不通、说的和信封不一样的不移；家里一个并进被忘掉的节点、行还完整的节点就是这样）。**有意的**（协调人 2026-10-31 定）：撤回列出的来历的行（拆出的那一行在 B 的父节点 Q 上，撤回 B 时列出它）在别的端变成桩，Q 就少了那一条拆分的线和理由：理由的文字可能说的就是撤回的内容，藏起来是更安全的一边。
- **调用方的账。** `log.admit`、`log.merge`、`nodes.wire_take` 都带这一端的账（`ledger`），`nodes.fold`、`nodes.wire_send` 的账必填（折叠和发都只按账里的名字和撤回）；行里有撤回而没给账的调用一律拒绝（经 C 入口是 `bad_input`，直接用 crate 的 Rust 调用方拿到错误），免得家因为一次没说自己留着什么的调用把节点删了。`log.merge` 的 `log` 不是整个日志时必须给账：核心看不出给的是不是全部，这一条是调用方的约定。`log.merge` 的 `incoming` 里有 `local` 的行就整批拒绝：`local` 的行从来不会从别的端来，这一端自己写的行直接进日志、过 `log.ledger`。这一端自己写的每一行都过一次 `log.ledger`（`retract.home` 只能从这里进账）；收到的行，账由 `log.admit`、`nodes.wire_take` 的回答给出。 只给了部分日志的调用（`log.merge` 只给了一部分行，或者这一端刚记下一个名字、一个撤回）之后，这一端其余的行哪些该变成桩，问 `log.reach`（给这些行的信封和账，回答 `stubbed`），不要自己按名字和拆分去算。
- **家留着什么**（协调人 2026-10-31 定，伙伴回来可以改）：家是一个节点被撤回的那一端（它自己写了这个节点的 `retract.home`）。家留着它自己的撤回够到的每一行（节点自己的行和清单列出的行）。**只有直接点名的忘掉拿得走**：家留着的一行，只有忘掉那个撤回的节点自己、忘掉这一行自己的节点、忘掉它的主体（`subject:`），或者一行列出了它的忘掉（`takes`），才变成桩；经过并入、拆出或别的节点够到它的忘掉，不管时钟，都拿不走它（`forget::View::kept_home`）。别的端照常：忘掉够到的都拿走。家里留着的行照常折叠，折到哪里就显示在哪里：撤回以后它的节点被并进别处，家里就显示在那里；家也可能把一个节点显示成被忘掉了（它并进了一个被忘掉的节点），而它的行还留着。**在家里按忘掉**，伙伴看到的就是忘掉的（协调人 2026-10-31 定）：家写的 `forget` 在信封里列出它的折叠在那个节点里显示的、家留着的行（`takes`，从 `nodes.retract` 加 `forget: true` 得到，每行最多 256 个，多了写几行同一个目标的忘掉），这些行就被直接点名、变成桩；和撤回一样不看到达顺序。别处写的忘掉列不出家留着的东西（那里只有桩），所以拿不走它们：它们留着、不显示。`nodes.fold` 的 `reached` 不列家还留着行的节点，也不列折叠可能把家留着的行放进去（或经过它并到别处）的节点（这一行自己的节点已经不在了也一样：它并进了被忘掉的节点，段经过拆出去的部分再并走）：经过并入的忘掉拿不走它们；宿主从不因为 `reached` 删 body，只删 `stubbed` 列的；忘掉列出了它们，节点没有留着的行了，才列出来。**列出行的忘掉只在家里写才算数**：`forget` 的 `takes` 记下写它的一端（账里这一项的 `homes`，一端一项），它只在写它的一端是够到那一行的撤回的家时才拿走家留着的行（`forget::View`）；别处写的忘掉列不出、也拿不走家留着的东西。列出行的忘掉哪一端都照收（`log.admit` 不看写它的一端是不是家）：它忘掉它的目标，和别的忘掉一样；`takes` 只在写它的一端是够到那一行的撤回的家时才算，哪一端都一样（别的端上撤回本来就把那一行变成桩），写它的一端的撤回后到的，到了才算，不看到达顺序。恢复出来的家（`nodes.home_take`）先写它自己的撤回（见下「家自己的备份」），它列出行的忘掉才在每个家都算。折叠也从不让家删它留着的行：落在被忘掉的节点上的拆分和段，是家留着的就不进 `stubbed`。整理不选被撤回的节点作并入的目标（偏好，不是规则：别的端照样可以并它，写了就算数）；家里它的整理只写 `local` 行。
- **家自己的备份**（协调人 2026-10-31 定，伙伴回来可以改）：日志页里被撤回的节点只有桩，所以家的导出文件另带家页（`Part::Home`，段的头是 `{"part": "home", "bytes": n}`，只在头写了 `home: true` 的第 2 版文件里）：同样的一批的外形，放家留着的整行（连 `local` 行）、它们的 body、`retract` 和 `retract.home`，由 `nodes.home_send` 按受众写出。body 照上线的检查，只是 `local` 标签的也放（`wire::carry_home`：家里被撤回的节点只有 `local` 的整理，而家页只在伙伴的电脑上打开）：密钥、太大、本机路径、受众标签、人在别处（按页里的建立行和调用方给的 `elsewhere`）照查，不通过的只放行、不放 body，`withheld` 写明为什么，调用方据此告诉伙伴文件里少了什么。页里的 `withheld` 也进清单（`Manifest::with_home` 读它，说扣下了却又带着 body 的页拒绝）。只有给伙伴电脑的文件能带它（`Manifest::with_home`，`sync.manifest` 的 `homes` 要 `holder` 是 `pc`），清单另记一项 `home`；站点和服务端写的文件不带，也打不开带它的文件（见上「日志页」）。恢复到一台新电脑：把每一页家页交给 `nodes.home_take`，连同这台电脑已经有的这个受众的行（`held`）；页里的每一行都必须是页里的标记，或页里的标记、这一端的账留着的行；每个 body 再照同样的检查查一遍，不是它自己的规范字节的（`bad_body`）、不通过的不收，`withheld` 写明为什么；这样的行照样存成完整的行，只是没有 body（不是桩：它没被忘掉，以后来了 body 就补上）。回答的行原样存成这一端自己的（换掉手里同一个 id 的行）、body 存下、账换成回答的 `ledger`：这台电脑就是家了。家页里的撤回是旧电脑写的，`homes` 里没有这一端，这一端在家里按忘掉写的列出行的忘掉在别的家就不算：所以回答的 `retract` 列出这一端欠的撤回：账里它是家（`home`）、而撤回的 `homes` 里没有它（`origin`）的节点，被忘掉直接点名的不列（那个忘掉已经拿走了家留着的一切；并进被忘掉的节点的照列，它留着的行还在），账里一行撤回都没有的也不列（没有哪一端知道它被撤回，没有可合的）；不给 `origin` 就都列。每一项是 `{audience, node}`（`node` 是 `node:<id>`，就是要写的撤回的对象），只列这一页的受众。宿主对每一个写这一端自己的 shared `retract`，**清单是空的**（`takes` 为空），和 `retract.home`，过 `log.ledger`，再照常发出去：同一个节点的撤回在账里合在一起，空清单不多够到什么（按这一端现在的折叠列的清单会把撤回以后才并进、拆进这个节点的行也列上，别的端就把第一次撤回没够到的行也变成桩），这一端只是成了每一端都知道的家。欠的只从账算（`home::owed`），所以宿主写到一半停了，再问 `nodes.home_owed` 就知道还欠哪些。手里已经完整的行，页里没带 body 的，不在回答里，所以不会被没有 body 的一份换掉。`filled` 列出 `held` 里原来是桩、现在有了 body 的行。然后照常经 `nodes.wire_take` 收日志页，日志页里的桩不会换掉家里完整的行。所以新电脑先同步过、手里只有桩，再导入家页也一样成为家。新电脑上已经忘掉的节点，家页里它的行收成桩。`sync_tests.rs` 对过：恢复到新电脑以后它是家，从服务端收的桩换不掉它；先同步后导入也一样（`filled`）；带密钥的 body 不进家页；`local` 的整理行连 body 进家页、恢复出来；服务端写或收家页都拒绝。节点的 body 在它的外形限制里到不了 `MAX_BODY_BYTES`（128 KiB），所以家页里太大的 body 先因为不合外形被扣下（`bad_body`）。
- **折叠**（`log.fold`）：按 `(hlc, origin, dseq, id)` 排；发生过的事（看到、判断、说了的话、段和段里每一句、判例、记忆写入、心情变化）都留着；会变的值（节点上她的看法 `node.view_changed`、一件事挂在哪 `link.attach`、人设字段、衣服）最后一行是现在的，之前的进 `history`；记忆退役是单向的，除非之后有一次恢复。级联（给一个对象算出要连带删的派生内容）还没有。
- **执笔权**（`lease.*`）只由服务端发，epoch 只增，移法：持有者自己交（`handover`，带它在每个写过的受众里最后的 `dseq`：`through` 是 `{受众: dseq}`，没写过的受众不列；搬家的提交也是一次 `handover`）；服务端直接签给 `to`（`force`，不带 `through`；站点现在只用它把她收回站点）。2026-11-16 起她固定住在站点，心不再随主人在哪台设备前跳来跳去；ABI 5 起核心不再有「服务端接管」（`takeover`），历史里已有的 `takeover` 照常折叠，主机失联由临时主机（代理凭证）接。**搬家时谁都不持有**：服务端签一份 `freeze`（`holder` 为空，`move` 是这次搬家，`from` 是冻结前的持有者，可带它的 `through`），这时每一端的 `lease.here` 都答 `frozen`，谁都不想；冻结中只有两种出路，都由服务端签：取消（`thaw`，回到冻结前的持有者），或提交（`commit`，签给搬家的目标，算一次从冻结前那一端的 `handover`，带冻结那份的 `through`，目标照 `lease.behind` 补齐再想）；别的请求一律拒（`frozen`），不在冻结中时取消、提交也拒（`not_frozen`）。`lease.here` 是持有者自己执行的那条：和服务端断开、主人又不在这个场所（本机输入或主人的设备经局域网连上来）满 3 分钟，它自己停下，不再想、不写她的行，只收主人写的、做完手上的事。临时主机接手时，持有者可能还在断线的那一侧想：它在凭证期内写的行归 `concurrent`，照常保留并标记（见下「临时主机」）。时间都是初值。每份执笔权（第一份除外）带 `from`：签出时站着的那一份的持有者，也就是 `lease.behind` 要等谁的行；以前存下的没有它。其中「失联、主人又不在多久算停下」是服务端的设置（`stopAfter`，微秒，1 分钟到 1 天，不给是 3 分钟）：服务端随 `lease.grant`、`lease.epoch` 把它交给持有者，持有者用它跑 `lease.here`；临时主机的判定用同一个值（连不上持有者满这么久）。
- **临时主机（代理凭证）。** 服务端可以预先给一台不持笔、能当主机、记录跟得上的端发一张代理凭证 `Deputy`（`{holder, under, issued, until, order}`：给哪一端、发证时站着的那一任、服务端发证时的时钟、到期的微秒时刻、主机给的次序，1 是主人最近在用的），有效期最多一天（`DEPUTY_MAX_MICROS`，契约 `timing.deputyMaxMs`）。它不是执笔权：不移动执笔权，不占任期。那一端连不上持笔的主机满停下时间、主人此刻在这一端、凭证是给它的、`under` 等于站着的那一任且没过期时，`lease.here` 答 `interim`：她在这里当临时主机，行写 `epoch: under`；连回主机、凭证过期、或主人离开满停下时间，就回到 `child`。服务端归类时（`lease::standings`、`log.fold` 的 `deputies`）只认自己发过的凭证：凭证期内由它的 `holder` 在 `under` 写的行归 `concurrent`（`with` 是 `under`），照常保留、折叠、给对象打标记；过期以后写的仍是 `not_holder`。不传凭证时一切和以前相同。发凭证的帧是 `lease.deputy`，只发给 hello 列了 `deputy` 的端；这样的端读通一份 `lease.grant` 或 `lease.deputy` 后回 `lease.taken`，服务端只凭它算送达，不凭累计 ack。
- **单机时期是第 0 代。** 一端还没见过任何执笔权（单机用、没连过服务端）时，她就在那里想（`lease.here` 不传 `lease`，答 `thinking`），她的行写 `epoch: 0`；服务端发的第一份是 1，没有哪一份是 0。这些行在每个受众里占着那一端自己的 `dseq`，第一次配对或同步时照原样整段带上去，在那个受众里排在它后来的行之前；从它知道第一份执笔权起，不再写 0，再写就被 `epoch_back` 拒收。
- **时钟不能被一次跑快带偏**（`log.clock_*`）：日志的时钟要存下来、只增不减，所以机器的钟跑快时盖的一行会让之后每一行都超前，服务端拒收超前 5 分钟以上的（`hlc::check_ahead`），这一端就一直同步不了。三条规则：时钟的物理部分用「校正后的时间」，即本机时间加上和服务端量出的偏差（`log.clock_offset`：请求发出、服务端的 `serverTime`、收到回答，取中点），偏差由调用方存着、每次握手和每次 `clock_ahead` 时重量；盖章时物理部分最多到校正后的时间加 5 分钟，再往后只走计数（`log.clock_next`、`log.clock_observe`），已经超出的时钟原地不动、`poisoned` 为真；修复（`log.clock_repair`）只给还没离开这一端的行重新盖章，从第一条超前的开始按日志顺序往后，并给出以后要存的时钟。离开过这一端的行永远不重盖：服务端收了它，它就没有超前。收到 `clock_ahead`（带 `serverTime`）时这一端的顺序是：量偏差，修复没同步的行，存新时钟，再发。
- **两个她只可能来自 `force`、临时主机和单机时期。**（临时主机见上：凭证期内写的行归 `concurrent`。） 折叠时对照执笔权的历史（`leases`）：旧 epoch 的行写在 `force` 签出之后的，是原来那台还在跑时写的，照样留下，标 `concurrent`，碰到的对象也标；第 0 代的行写的时候别的端已经持有执笔权的（签出时间早于这一行、持有者不是它自己），是她在别处住着时这台被单机用了，同样标 `concurrent`，`with` 是当时那一份；那时还没有任何一份、或那一份就是它自己的第一份（时钟稍快会让单机的最后几行排在签出之后）的，是同一个她，不标；历史里 `takeover` 之后迟到的旧行是她自己的记忆补上来，不标；不是那个 epoch 的持有者写的（`not_holder`）、交出以后还写的（`after_handover`）是执笔权的 bug，列在 `standing` 里查。同一个 epoch 出现两次时，先签的算，再按持有者的字节序（`lease.newer`）。

- **哪一端能存哪个受众**（`myriad_persona_log::holder`，2026-10-30 起）：`holder` 是 `{core, owner}`，`core` 是 `pc`（伙伴的每一台电脑）、`server`（服务端，今天是站点的后端）或 `child`（手机、XR 这些子机核心），`owner` 是伙伴在私聊受众里的 id。服务端存所有受众，只是哪一端都不存 `local-owner` 或别的伙伴 id 的私聊，除非那就是它的 `owner`（见「伙伴的 id」）；服务端的 `owner` 必须是伙伴 id（`Holder::check`，`local-owner` 或别的写法整次拒绝）；电脑的 `owner` 必须是伙伴 id 或 `local-owner`（账号 id 之类的别的写法整次拒绝）；电脑只存伙伴自己的私聊（`personal:<owner>`，只有伙伴一个人）和她自己的（`own:`）；子机核心不存日志。所以群的日志、群里成员的人物节点、别人和她的私聊永远到不了伙伴的电脑：`log.answer` 不发给它，`log.admit` 和 `nodes.wire_take` 在它那一端拒收。按受众判就够了：伙伴私聊里的主体只能是伙伴，她自己的受众里没有主体（`Row::check`），节点关系的另一头按同一个受众算 id。这是伙伴倾向同意、还没最终定的默认（原生 SYNC.md 问题 3），改它就是改所有端。

| 调用 | 输入 → 输出 |
| --- | --- |
| `lease.here` | `{me, lease?, now, disconnectedSince?, ownerHereAt?, stopAfter?, stoppedAt?, deputy?, hostUnreachableSince?}` → `{state: "thinking"}`、`{state: "stopped", stoppedAt}`、`{state: "child"}`、`{state: "frozen"}`（搬家中，谁都不持有）或 `{state: "interim", until}`（临时主机，见上；只在给了 `deputy` 时出现）。还没见过任何执笔权的那一端不传 `lease`：单机，`thinking`，她的行写 `epoch: 0`。`stoppedAt` 是持有者自己停下的时刻：给了就一直答 `stopped`（断着线、主人回来也一样，那期间执笔权可能已经换了一任），直到连回来、服务端用 `lease.epoch` 说执笔权还是它的，调用方才不再传 |
| `lease.move` | `{lease, request, issued}` → `{granted: Grant}` 或 `{refused: 理由}`；`request` 是 `{handover: {from, epoch, to, through?}}`、`{force: {to}}`、`{freeze: {move, through?}}`、`"thaw"` 或 `{commit: {to}}`（ABI 5 起没有 `takeover`，也不收 `now`、`holderLastSeen`、`holderPlace`、`ownerPlace`、`stopAfter`）；`issued` 是服务端给新一份的 rev，必须晚于现在这份 |
| `lease.newer` | `{a, b}` → `{newer: "a" \| "b"}` |
| `lease.behind` | `{through?, from, held}` → `{behind}`：新执笔的那一端开始想之前还在等什么。`through` 是交出那份的 `{受众: dseq}`，`from` 是交出的那一端，`held` 是这一端每个受众的版本向量 `{受众: {端: dseq}}`；`behind` 是还没补到的受众和要补到的数，空的就是补齐了、可以想。`force`（以及历史里的接管）没有 `through`，不用等 |
| `log.admit` | `{rows, now, known?, members?, ledger?, epochs?, holder, peer}` → `{accepted, refused?, clockAhead?, ledger, epochs}`：查的是别的端来的一批；批里有撤回时必须给 `ledger`；列出行（`takes`）的 `forget` 也照收（不看写它的一端是不是家：`takes` 只在它是家时才算）；`holder`（这一端）必填（ABI 2 起），它不能存的行拒收（`not_held`，`Holder::holds_row`：它不能存的受众，和任何受众里以别的伙伴 id 或 `local-owner` 为 id 的 `subject:`、`affect:` 对象或主体），只有这样一行的桩照收（受众是它能存的，只占位置，`Holder::holds_stub`），`forget` 和撤回连桩也拒收（它们没有桩：一行别的 id 下的忘掉留在账里，以后迁移会把它变成忘掉这个伙伴）；`peer`（对方的 id，按它的连接）必填，和 `holder.owner` 不一样整批是 `bad_input`（见「只在同一个 id 之间同步」）；`known` 只在一个伙伴里算数（见「伙伴的 id」）；拒收的理由分「一直拒」（只有 `envelope`：这一端的核心读不了这一行，比如新版本的种类、新版本的行格式，哪一端拒都一样）和「这会儿拒」（`audience_changed`：对象在哪个受众是先到的那行定的，群成员站点也可能没给，两端可能拒的是不同的行；`epoch_back`、`not_a_member`、`not_held`、`local`）。一直拒的行**只有种类是这一端的核心认得、而且只说它自己的那些**（`Row::may_place`：规则是 `Event` 或 `Latest`，不指向别的节点，`may_forget` 也不成立），又有位置（共享、有 `dseq`、端和时钟读得了、这一端能存它的受众），才收下它的位置：一行 `log.refused`，同 id、同端、同 `dseq`、同时钟、同受众，作者是主人，对象是 `refused:<行 id>`，没有主体、没有 payload，折叠里什么都不是；`refused` 里照样列出这一行，带 `placed: true`，宿主拿去计数、告警。收得下位置的是认得的种类而信封这一端不收的：新版本的行格式（`version` 比这一端的高），或者写的一端把字段写错了。这样这一端那一端的数接得上，不会每次连上都再要这一行、后面的行一直挂在 `beyond`、永远「缺一行」。位置只由那一行定，哪一端拒都是同一行；它跟别的共享行一样往外发，从这一端拿到它的端也接得上；一端收下了那一行本身，就留那一行（`log.merge`：位置来了算重复，行来了顶掉位置，进 `filled`）；**忘掉了的位置和桩一样**，两个方向都胜过整行，留下的是那一行的桩。**这一端的核心不认得的种类从不收成位置**，不管叫什么名字：它可能忘掉、退役或够到别的行，这一端看不出来；**忘掉、撤回也从不**（`Row::may_forget`：种类是 `forget`、`retract` 或以它们加 `.`、`_` 开头的，规则是忘掉、撤回、家的，对象是 `subject:`、`row:` 的，带 `to` 或 `takes` 的）：位置会让各端的数越过它，它要忘的就永远读得到；它们照旧是个洞、每次都再要，等读得了它的核心来收。这会儿拒的也不占位置，照旧挡着。新种类照旧在每一端都读得了以前写成本地行；这一端自己写的行走 `log.ledger`，不过 `log.admit` |
| `log.answer` | `{rows, theirs, holder, here}` → `{rows, notHeld?, heldBack?}`：一个受众里对方（持有这个受众的 `theirs`）缺的行，`forget` 在前；行跨了受众是 `bad_input`；`holder`（对方）必填（ABI 2 起），对方不能存这个受众时什么都不给，`notHeld: true`；对方不能完整存的行发成桩、`forget` 不发，都列在 `heldBack` 里（同 `nodes.wire_send`）；`here`（这一端的 id）必填，和对方的 id 不一样是 `bad_input`（对方是子端时不查：它不存日志，照旧什么都不给）。只给 ABI 2 以前的日志用：给的行里有带 `to`、`takes` 的，或有撤回、`shared` 的作者 `rule` 的行或 `node.standing`，是 `bad_input`（`local` 的本来就不发）（这样的日志发什么要看这一端的账和对方的 ABI，只有 `nodes.wire_send` 看） |
| `log.canonical` | `{row}` → `{row, canonical, digest}`；信封不对就是 `bad_input` |
| `log.clock_next` | `{last?, now, offset, node}` → `{rev, poisoned}`：`now` 是本机时间，`offset` 加上它是服务端的时间 |
| `log.clock_observe` | `{last?, seen, now, offset, node}` → `{last}`：`seen` 最多把物理部分推到上限 |
| `log.clock_offset` | `{sent, serverTime, received}` → `{offset, uncertainty}`（微秒） |
| `log.clock_repair` | `{last, floor?, unsynced: [{id, hlc}], now, offset, node}` → `{last, restamped}`；`floor` 是确知别处收过的最新 rev |
| `log.fold` | `{rows, leases?, deputies?, ledger?}` → `{objects, standing?}`：`ledger` 是这一端的账，和 `nodes.fold` 一样（调用方要给：没给就只算给的行里自己的忘掉和撤回）；每个对象的 `rows`、`current`、`history`、`retired`、`concurrent`，或只有 `forgotten`；被撤回的对象带 `retracted`（写过撤回的各端），不是家的一端只有这一项 |
| `log.holdings` | `{rows}` → `{vector, beyond?}`：一个受众的行里每一端连续持有到第几条，和跳号之后先到的；行跨了受众是 `bad_input` |
| `log.ledger` | `{rows, ledger?, holder?}` → `{ledger}`：账加上这些行（这一端自己写的，或整个日志）给的项；信封不完整的行是 `bad_input`；给了 `holder`（这一端），它不能存的行（`Holder::holds_row`）也是 `bad_input`（这样一行的桩照记，和 `log.admit` 收的一样；`forget` 连桩也不行），所以这一端从不写出关于别的 id 下的伙伴的行。宿主写行时都给 `holder` |
| `log.merge` | `{log, incoming, ledger, holder?}` → `{log, added?, stubbed?, filled?, relabelled?, duplicates, conflicts?}`；给了 `holder`（这一端）且它按伙伴 id 走时，手里一行 `local-owner` 下的桩（从没迁的一端扣下来的，宿主的毛病），来了它迁到这个 id 以后的完整行，就补上它、列在 `filled`，除非账本在这里拿走它（那它还是桩，`filled` 不列，但换成迁过来的信封、列在 `relabelled`；来的迁过来的那一行也已经是桩时，手里的桩换成它的信封、列在 `relabelled`，两边存的是同一行（都没有正文）；不是迁过来的同一行则是 `same_id_differs`）；`ledger` 必填（ABI 2 起，没有就给空的）：后来的一批里没有撤回，也不会因为少给了账把家留着的行变成桩；`log` 可以只给和这批有关的行；`incoming` 里有 `local` 的行是 `bad_input`；家里桩不换掉完整的行，完整的行补上桩（`filled`） |
| `log.missing` | `{mine, theirs}` → `{missing: [{origin, from, through}]}` |
| `log.reach` | `{rows, ledger}` → `{stubbed}`：给的行（这一端日志里的任意一部分，信封就够，桩也行）里，账现在在这一端拿走、还完整的那些，排好序；信封不完整的行、没给账都是 `bad_input` |

载荷不在行里，另存、封好，按行的 `payload.ref` 取。对话、记忆和心情这几种行的载荷，每一端都按同一种形状写（`myriad_persona_log::payloads`，规范 JSON，时间是 Unix 毫秒；读的一端不认识的字段照样收、忽略）。谁说的、谁写的看行的 `author`，关于谁看 `subject`：

| kind | 对象 | 载荷 |
| --- | --- | --- |
| `segment.open` | `segment:<id>` | `{at, place}`：`place` 是 `web`、`app`、`group` 或别的界面 |
| `segment.line` | `segment:<id>` | `{at, text, line?, replyTo?, pictures?, card?, passed?}`：`line` 是写它的那一端自己的消息 id；`pictures` 是这句带了几张图（图本身不同步），只有图的一句 `text` 为空；`card` 是和这句一起的卡片 id（她的话和卡是一条消息），只有卡的一句 `text` 为空（ABI 4 起）；`passed` 是 `[{start, end, from}]`：这句 `text` 里哪几段是说这句的人转来的别人的话（比如转发来的一条消息），`start`、`end` 是 `text` 的字节位置，落在字符边界上、不空、一段在前一段之后，`from` 是那段话是谁写的（聊天软件给的名字，没给就是空的）；这几段不是说这句的人自己的话，各端都当成转来的读，不当成他们说了自己什么。随这句来的文件只在 `text` 里写名字，文件的内容不在里面。没有转来的话就不写，字节不变（ABI 7 起） |
| `segment.close` | `segment:<id>` | `{at}` |
| `card.version` | `card:<id>` | 一张卡现在的样子，见「卡片」：`{at, id, kind, scene, subject?, title, state?, facts?, view?, actions?}`；作者是她或 `rule`，不是主人 |
| `card.answered` | `card:<id>` | `{at, action, version}`：主人点了哪个 action，点的是哪一版（那一版 `card.version` 行的 id）；作者只能是主人 |
| `memory.write` | `memory:<id>` | `{at, text, kind, replaces?, cues?, speaker?, source?, when?, evidence?, refs?, happened?, wordsAt?}`：`replaces` 是它取代的 `memory:<id>`；`cues` 是写的那一端当时给它的找回线索（模型生成，别的端不重算）；`speaker` 是它从谁那里来：`her`（她说的、她自己想到的）或 `partner`（伙伴告诉她的），它当不当得了关于伙伴的事实看这个，各端照写的保留；`source` 是写的那一端自己的来路词（小写字母、数字、`_`，最多 32 个），核心不列清单，谁也不用讲别的端的词：认识的端照原样保留，不认识的端当成「别的端记下的」那一种；`when` 是它什么时候该被想起（最多 3 条、每条不空且最多 60 个字，就是写它那一端抽取时 `chat_remember` 给的 `whenFor`；`cues` 是找它用的词，`when` 是该想起它的场合），别的端照收、不再问模型，没带的只靠它的词被想起；`evidence`（ABI 8 起）是写的那一端记下的证据原样（一段引文，或一小段 JSON：看法的证据里写着它关于什么 `about`、它长自哪几条 `grewFrom`，`myriad_merope::views::view_of` 靠它认出看法），不空、最多 4000 字（`myriad_memory::record::MAX_EVIDENCE_CHARS`）；`refs`（ABI 8 起）是它靠的原话，`<种类>:<id>`（`message:<id>`……，写的那一端自己的 id），不收 `memory:`，排好序、不重复、最多 64 条；`happened`（ABI 8 起）是它说的事什么时候发生，和快照里记忆的 `happened`、节点条目的 `happened` 同一个样子；`wordsAt`（ABI 8 起）是正文和种类上次改的时刻（Unix 毫秒，不是负数），只为补线索、补依据再写一遍旧话时照旧时刻写，没有的按这一行自己的时钟算。这四样没有就不写。上线时 `refs` 按 id 查（只查路径和已知形状的密钥）；`evidence` 按它自己的判定查（`myriad_nodes::evidence::may_leave`，FFI `memory.evidence_may_leave`）：按她的话的全套规则（密钥、随机长串），外加串里任何位置出现本地路径都不过（前一个字符不是 ASCII 字母数字、也不是 `.` `_` `-` `~` `@` `+` `/` 时开头的 `~/…`、`/名字/…`、`C:\…`、`\\共享`，所以紧挨中文字的 `读了/Users/…` 也算；以及任何位置的 `file:/`；单独的 `~`、`/help`、`/tmp` 这样只有一段的、`和/或`、`12/15`、网址里的路径段都不算）；整串再按已知形状的密钥查一遍（`{"password":"…"}` 这样拆开查不出的），和线上扫整条正文一样；证据是 JSON 对象或数组、且没有同一个对象里重复的键时，逐个字符串（键也算）查，顶层的 `grewFrom[].id`（看法）和 `grewFrom` 里直接列的 id（「想要」「疑问」）是各端实际写的记忆 id 就能过：站点的 `mem_`、`own_`、`grp_` 加 32 位小写十六进制，Mac 带短横的 UUID；别的样子一律照她的话查（没有前缀的 32 位十六进制、`token_…` 这类和密钥分不开，不过）；端上新起一种记忆编号时在 `evidence.rs` 的 `KINDS` 里加；写进日志的 id 用日志里的那个（`memory:` 后面的部分），不用写的那一端自己另起的；有重复的键时按原串整段当她的话查。线上对证据用的就是这同一个函数，所以预检过的证据线上不会因为它扣下。不过的整行正文扣下，和她的话里有密钥时一样。**自己拼 `memory.write` 的宿主，写之前必须先用同一个判定预检 `evidence`，不过就不带 `evidence`、记忆照写**，不然这条记忆在别的端永远收不到。经 `memory.ends_*` 写的不要预检，整份交给核心，由核心判（见「一条记忆在两端和日志之间」的 `local.evidence`）：先滤成空的会被当成这一端没有，收取时那份就清掉了。**一条记忆在两端之间怎么定**（哪一版的正文算数、依据和线索怎么合、在用还是退役、写不写回去）只在 `myriad_memory::ends` 写一份，各端经 `memory.ends_*` 调它，见「一条记忆在两端和日志之间」；各端不再自己判。`when` 两端都有时合起来：合起来不超过 3 句时一句不丢，超过时按内容定留哪 3 句（`myriad_merope::cues::merge`），和哪一端、谁先谁后无关 |
| `memory.retire` | `memory:<id>` | `{at, why, by?}`：`by` 是现在说着这件事的那条 |
| `memory.restore` | `memory:<id>` | `{at}` |
| `affect.change` | `affect:<subject>` | `{at, valence, arousal, band, cause}`：变化之后的心情，0 到 100；`cause` 是类别，不是原话 |
| `speech.said` | `speech:<id>` | `{at, text, place, source, called, thing?, exit, extent, heard?, interrupted?, line?, groupName?}`：她说过的一句和送到了多少（「说过的话」账，`speech.*`）；对谁是行的受众和 `subject`。`source` 只收 `SPEECH_SOURCES` 里的（就是 `myriad_merope::speech::Source` 的名字，写入时校验：日志只追加，错的词写进去就永远在），`exit` 是那一端走的出口，`extent` 是 `full`、`gist`、`marker`、`notice`、`none`，`groupName` 是群里的行当时的群名 |
| `persona.field` | `persona:<字段>` | `{at, field, value}`：人设的一个字段现在的值，照 `myriad-persona-sync` 的写法，清空是 `null`；之前的行就是字段历史 |
| `state.write` | `state:<实体种类>:<id>` | `{at, format, kind, id, state?, body}`：她的一条记录现在的样子，就是 `myriad-persona-sync` 的实体（`kind`、`id`、`state`、`body`，修订和来源是行自己的时钟和端），一行一个实体（一张表情包、一条意图、一个主体的锚点、一篇日记），不是整张清单。`format` 是写它那一端的实体格式版本（`FORMAT_VERSION`，现在是 4）：和这个核心相同时 `body` 必须是它的规范形（`entity::check_body`）；更早而还读得懂的（2、3）照写时那一版的样子读；`format` 装不下这一类（第 3 版的 `on_mind`）拒收；更晚的这个核心查不了，不收也不上线（`no_shape`），升级以后再要。只收 `STATE_KINDS`：衣服、日记、意图、主动说的话、对伙伴的状态和心情锚点、节奏、此刻在做的、体征、连载、海龟汤、表情包、底色（不认识 `undertone` 的旧核心整行拒收，所以主机先等各端都钉到认识它的提交再写）、心里挂着的事（`on_mind`，ABI 8 起，见上）；记忆、心情变化、说过的话、对话有自己的行，字段历史就是 `persona.field` 的历史，各端穿哪套不同步。受众按种类定死（`STATE_AUDIENCES`，`Row::check` 拒收别的）：她自己的（`own:`）是衣服、节奏、此刻在做的、体征、连载、表情包、底色；只在她和伙伴之间的（`personal:<伙伴>`，只一个人）是心情锚点、对伙伴的状态、意图、主动说的话、海龟汤；日记两种都行（她自己一天的、和伙伴那次对话的）；心里挂着的事也两种都行，按 id 定：`owner` 只在 `personal:<伙伴>`，`own` 只在 `own:`，清空（`deleted`）也一样，对不上的上线时扣下（`audience_tag`，`payloads::state_fits`）。上线前正文按规范形再查一遍密钥（`myriad_nodes::wire`），实体里没有凭据字段（`no_record_names_a_credential`） |
| `case.*` | `case:<id>` | 判例的每一行：`disagreed` `{at, about, view, conversation?, message?, theirs?, node?, ask?, said?, act?, doer?}`，`insisted` `{at}`，`reconsidered` `{at, newReason, reason?, quote?, message?}`，`persuaded`、`owned` `{at, message?}`，`work` `{at, files}`（只有路径，所以永远只在写它的那一端），`tested` `{at, result, source}`（`passed`、`failed`），`outcome` `{at, result, basis, source}`（`worked`、`failed`；`rollback`、`tests`、`they_said`），`verdict` `{at, right, basis}`；id 都是写的那一端自己的 |

节点（`node.*`）和判过的事（`case.*`）的载荷随节点的规则一起进来，不在这张表里。

## 伙伴的 id（`partner.*`）

伙伴私聊的受众是 `personal:<id>`。以前 Mac 用 `local-owner`，站点用它自己的账号 id。伙伴 2026-10-30 定：换成一个新的 id，两端都用它。2026-10-31 协调人把模型改简单（伙伴回来可以改）：**id 由站点发，Mac 只从认证连接拿；文件不改变已有的 id，只有空的、从没连过的一端才认文件的 id**。规则在 `myriad_persona_log::partner` 和 `myriad_nodes::migrate`。

- **形状**：`partner_` 加 32 个小写十六进制数字：前 12 个是生成它的时间（Unix 毫秒，不早于 2025 年），后 20 个是随机数（80 位）。它是 id，不是凭据，不开任何东西。
- **谁生成**（`partner.mint`）：站点，每个账号一次（不是账号 id 本身）。时间和 10 个随机字节由调用方给，核心不读时钟和随机源。Mac 从不生成。
- **Mac 怎么拿到**（`partner.link`）：只从连到伙伴自己账号的认证连接（站点的 `welcome` 里的 `partner`）：子端连接（`host` 是 `site`）和她住的那台设备的宿主连接（`host` 是 `app`）都算，宿主连接只在那台设备还持有她的租约、`hostEpoch` 对得上时才 welcome，所以丢了她的设备听到的是 `host_moved`，拿不到 id；局域网对端和文件都不算。还是 `local-owner` 的 Mac 在子端连接上拿到站点的 id，就在这条连接上第一次同步以前迁一次（`from` 是 `local-owner`）；她住的那台设备在宿主连接上什么都不同步，只在她的写入停下时迁：拿到 id 以后第一次停下她的写入时就迁，最晚在下一次每日备份以前（`host.freeze` 的 kind recover 从每日备份把她带回来，备份还是 `local-owner` 的话，带回来的正是站点不收的私聊）；为搬回冻结（kind move）时还没迁的，在说它冻了什么、把她送回以前迁；说过冻了什么以后才迁的，迁完再说一次（清单里的行换了 id）。所以她回到站点时已经在站点的 id 下（站点不存 `local-owner` 的私聊）。每日备份什么时候做、怎么停下她的写入，写在原生和网站的仓库里（`uncertain`，要去那边核实）。因为 `host_moved`、`host_frozen` 被拒的子端拿不到 welcome，也就拿不到 id；她回到站点以前它和哪一端都不同步，到时再迁。已经是这个 id 的（连过的，或从文件认的就是它）什么都不做，除非 `audiences` 里还有 `personal:local-owner` 或 `here.moving` 还在：那是上次迁到一半断了，`from` 照样是 `local-owner`，再迁一次（迁移跑两次结果一样）。`here.moving` 是正在迁去的那个 id：`theirs` 不是它就拒绝（先把那一次迁完）。`audiences` 里有别的伙伴 id 的私聊（不是 `theirs`）一律拒绝，不论这一端有没有 id：一端不能用两个 id。空的 Mac 收过头里没有伙伴的旧文件（`partner.file` 回答 `filed`，这一端记下，`here.filed`）以后第一次连，回答带 `confirm`：那些行可能是别人的（Bob 的旧文件），先问伙伴「把这些迁进这个账号吗」，问的时候要说明文件里她自己受众（`own:`）的记忆也会一起进这个账号；答是就迁，答不是就先把这台 Mac 清空再连（清空以后没东西，也就不再 `filed`）；`filed` 一直留到从 `local-owner` 的迁移做完（`moving` 清掉的同一次写入）或这一端清空，所以迁到一半断了，再连还会问；迁完以后不再问。是别的 id 的一律拒绝，连过的、从文件认的都一样：从文件认的 id 下可能是别的账号的伙伴的东西（Bob 的导出导进了 Alice 空的 Mac），哪一次连接都不把它迁进另一个账号。原生要做的：这时提出把这台 Mac 清空（从空的开始）再连。她住的那台设备例外：它在宿主连接上被拒，或 `confirm` 答了不是，绝不提出清空（清空那台设备就是丢掉她本人），只是不把她搬回去：已经为搬回冻结的就冻着，等这次搬家取消再解冻（`host.thaw`），没冻的照常住着；并告诉伙伴她为什么搬不回去。没连过的 Mac 就一直是 `local-owner`。没有别名表、没有比大小、没有 `others`。
- **文件**（`partner.file`）不改变一端已有的 id：只有空的、从没连过的一端才认文件的 id。文件头里的伙伴 id 就是这一端的 id 时收；这一端还没有 id（还是 `local-owner`）、`personal:` 和 `own:` 里一行都没有、也从没连过（核心按调用方给的 `here` 查：`audiences` 是这一端有行的每个受众，`linked` 是 id 是否从连接来的）时，可以把文件的 id 认作自己的（`adopt`，伙伴 2026-10-30 定：「空的 Mac 直接认文件」）；头里没有伙伴的旧文件（页在 `local-owner` 下）也只有这样的一端能照原样收。别的一律拒绝：认过一个 id 的一端不会再被别的文件换掉 id，有 id 的一端也不收 `local-owner` 下的页。回答的 `id` 就是收这个文件的页时 `nodes.wire_take` 的 `holder.owner`。空的一端照原样收了旧文件时回答带 `filed`，调用方记下，到从 `local-owner` 的迁移做完或这一端清空为止都放进 `here.filed`；`filed` 的一端不是空的，所以不再收别的文件（有 id 的、旧的都不收）。`audiences` 里有别的伙伴 id 的私聊（不是这一端的 id）时一律拒绝，头里就是这一端的 id 也一样。`here.moving` 还在、或 `here.filed` 的一端也不认文件的 id、不收旧文件，即使它是空的。**迁过的 Mac 恢复迁移以前的家的备份**（文件头里没有伙伴，页在 `local-owner` 下）只能在一台空的 Mac 上：照原样收进来（`filed`），再连上，经 `confirm` 问过伙伴以后迁；有 id 的 Mac 不收这样的文件。**限制**（协调人定，伙伴回来可以改）：有东西、没连过的 Mac 收不了另一台没连过的 Mac 的文件；要在两台 Mac 之间搬，要么两台都连上，要么导入到一台空的 Mac 上。
- **谁也不存别人的伙伴私聊**（`Holder::holds`）：哪一端（服务端也是）都不存 `personal:local-owner` 或 `personal:<伙伴 id>`，除非那就是它自己的伙伴（`holder.owner`）；几个人的 `personal:a,b` 里有 `local-owner` 或别的伙伴 id 也不存。所以没迁的旧 Mac 发来的 `local-owner` 一批被拒收（`not_held`），不会按同样的节点 id 存进站点；`#674` 还没上线，这样可以。服务端的 `holder.owner` 是这个账号的伙伴 id（必须是，`Holder::check`），一个账号一份日志。每个受众里也一样（群、别人的私聊、她自己的）：对象是 `subject:` 或 `affect:` 而 id 是 `local-owner` 或别的伙伴 id 的行（没迁的 Mac 写的她对伙伴的心情，别人伙伴的），主体是这样的 id 的行也一样，每一端收的时候都拒收（`not_held`，`Holder::holds_row`），`nodes.home_take` 也一行一行这样查；`nodes.wire_send` 和 `log.answer` 发的时候按对方的 `holder` 把这些行发成桩（只留位置，对方的计数没有缺口；`forget` 没有桩，不发），都列在 `heldBack` 里，收的一端照收这样的桩（`forget` 从不），`nodes.home_send` 不把它们放进家页。**只在同一个 id 之间同步**（协调人 2026-10-31 定）：`local-owner` 下的一端和伙伴 id 下的一端、两个不同的伙伴 id 下的两端，不互相发也不互相收（`nodes.wire_send`、`log.answer` 的 `here`，`nodes.wire_take`、`log.admit` 的 `peer`，`partner::exchange`，两个方向都是 `bad_input`；子端不存日志，照旧什么都不给，不看它的 id）。她自己的受众（`own:`）不带 id，跨 id 发过去的行在那边只能是桩，永远占着那一行的位置。没连上的 Mac 本来就没有服务端的连接，这一条只是写下来、由核心守住。**对方的 id 从哪来**：连站点时，站点总拿账号的伙伴 id 作 `peer`（`hello` 不说设备按哪个 id：列了 `partner` 能力只说明它认识这个字段，不说明它已经迁了），把关的是设备自己的核心：设备拿站点 `welcome` 里的 `partner` 作 `peer`，站点的 `holder.owner` 也是它；设备的 `holder.owner` 还是 `local-owner` 时，它发（`nodes.wire_send`、`log.answer`：`here` 对站点的 `holder`）和收（`nodes.wire_take`、`log.admit`：`peer`）两个方向都被 `partner::exchange` 拒，要先迁到这个 id（`partner.migrate`）。搬回时她住的那台设备经 HTTP 发她的页，也拿宿主连接 welcome 里的 `partner` 作对方的 id（站点的 `holder.owner`）。不认识 `partner` 的旧端核心里没有这一条，它发来的 `local-owner` 私聊和关于伙伴的行在站点照上面的规则拒收（`not_held`）。局域网上两台设备的 `peer.hello`、`peer.welcome` 都带 `partner`（它按的 id），对方拿它作 `peer`（`shared/her_link_contract.json`）。文件：`peer` 是文件头里的伙伴 id，没有就是 `local-owner`（`nodes.wire_take` 收日志页、`nodes.home_take` 收家页都一样），所以文件也由 `partner::exchange` 守住，`partner.file` 先按它的规则答了这一端按哪个 id 收。正在迁的一端（`moving`）按 `local-owner` 走，不管 `id` 写了什么：迁移最后才写 `holder.owner`，交换的调用只看两边的 id，所以这一条靠写的顺序守。文件照原来的规则（空的一端认文件的 id、`filed`、先问伙伴）。所以有 `heldBack` 的只会是宿主的毛病（日志里有了不该有的行），报出来让宿主修。`nodes.wire_take` 认伙伴的人物节点时，伙伴 id 的伙伴也认 `person:local-owner`（迁移以前的写法）。
- **怎么带过去**：「她的连接」协议 1 的 `welcome` 多一个可选的 `partner`（站点的伙伴 id，字符串）。认识这个字段的一端在 `hello` 的 `capabilities` 里列 `partner`；站点只在 `hello` 列了它时才放（子端连接和宿主连接一样），所以旧的一端收不到它。`hello` 不带 id。导出文件见「同步」›「文件头里的伙伴」。
- **迁移**（`partner.migrate`，纯函数）：受众 `personal:<from>` 改成 `personal:<to>`，主体是 `from` 的改成 `to`，以人为 id 的对象（`subject:<from>`、`affect:<from>`）也改，伙伴私聊和她自己的受众里都改；行的 id、`origin`、`dseq`、`hlc` 都不动，所以同一行在每一端迁出来都是同样的字节。**账也一起迁**：给这一端的账，回答迁过的账，受众和以人为 id 的目标一样改，所以迁移以前「忘掉关于伙伴的全部」在迁移以后照样够到新 id 下的行。body 里提到伙伴的地方：片段和条目的受众标签、伙伴私聊里 `person:<from>` 的键（`node.created` 的 `key`、`node.related` 的 `to`、`node.absorbed` 的 `into`；她自己的受众里人的键算出的 id 就按键本身，改了就指到别的节点，所以不改）、谁知道、谁的进度，迁完重新给出规范字节。别的受众（群、别人的私聊）一行不动。同一端在同一受众里的同一个 `dseq` 落到两行上是 `clashes`，迁移补不了：留原来就在 `personal:<to>` 下的那一行（没有的话留日志顺序先的那一行），另一行不在回答的 `rows`、`bodies`、`moved` 里。宿主默认把它另放到日志外面（留着、不同步，她的东西不丢），伙伴说了才删：留在 `personal:local-owner` 下，`audiences` 就一直有它，`partner.link` 每次都会再迁。以后来的一行落在 `personal:<to>` 下那一行的位置上（`log.merge` 的 `SamePlace`），是同一种撞上、晚到了，照样办。主体或以人为 id 的对象（`subject:`、`affect:`）是 `to` 以外的伙伴 id 的行、受众里有 `to` 以外的伙伴 id 的行，以及受众或目标是这样的账（宿主的毛病：哪一端都不存它们），迁移整次拒绝：那是别的伙伴的，哪一次迁移都不把它变成这个伙伴的。`from` 只能是 `local-owner`：伙伴 id 下的行是那个伙伴的，不在伙伴 id 之间迁；站点账号 id 下的行迁不了（它们的节点 id 是按账号 id 算的），所以不会悄悄迁成对不上的节点。迁到一半断了再迁一次结果一样：已经在新 id 下的行照旧。核心读不了的节点 body 一字不改，它的行列在 `unread`（排好序），调用方可以看哪些可能还写着 `local-owner`。**站点要确认**（`uncertain`）：`personal:<账号 id>` 下一行都没有（不只是节点行），`own:` 里没有以账号 id 为 id 的对象（`subject:<账号 id>`、`affect:<账号 id>`），账里也没有这样的目标。有的话要另有一条认可过的迁法，不在这一版里。调用方按受众存的东西（`known`、`epochs`、执笔权的 `through`、版本向量、下一个 `dseq`）用 `personal:<to>` 改键，计数接着原来的往下数。判过的事（`case.*`）的载荷对核心是不透明的，迁移不读也不改，里面写着的 id 由宿主自己迁。**写回的顺序**：能放进一个事务就放进一个事务；放不进时，第一次写以前先把 `here.moving` 存成要迁去的 id，然后写回 `moved` 的行和 body、她自己受众的行、账和按受众存的东西，最后一次写里存新的 id 和 `linked`、清掉 `filed` 和 `moving`。这样中途断了，`partner.link` 看到 `moving` 还会回答 `from: local-owner`，再迁一次把剩下的补上。
- **节点的 id 不随伙伴的 id 变。** 伙伴私聊（`personal:<一个人>`，这个人是 `local-owner` 或任何 `partner_…`）里的节点 id 用一个固定的名字算：受众按 `personal:local-owner`（`myriad_nodes::key`）。这就是每台 Mac 一直用的那个，所以已有的 id 都不变，迁移只改受众的标签：每一行的对象、信封里的 `to`、`takes`，账里的节点都照旧成立。几个人的 `personal:a,b` 照受众本身算，也不迁。所以节点 id 只在（账号，受众）里唯一：两个账号的伙伴私聊里同一个键是同一个 id。按节点 id 存东西的一端如果放着几个账号，键里要带账号和受众，不能只用节点 id。`log.admit` 的 `known`（对象已经在哪个受众）也只在一个伙伴里算数（协调人 2026-10-31 定）：已知的受众和进来的行的受众是同一个伙伴的，才因为换了受众拒收（`audience_changed`）。伙伴私聊算那个伙伴的；她自己的受众、别人和她的私聊算这一端的伙伴（`holder.owner`）的；群可能是任何伙伴的：只有 `members` 列出了群里的人、而这个伙伴不在里面时，才不算他的；没列出或列表是空的（站点今天就这样）照样算，不知道的事从不放松这条检查。别的伙伴私聊下的同一个 id 是别的账号的节点，不算；同一个伙伴把一个对象从私聊挪到他在的群（或反过来、或从她自己的受众挪进私聊）照样拒收。
- **「关于你」只有一个**：伙伴私聊里 `person:<这个私聊的伙伴 id>` 和 `person:local-owner` 都是「关于你」，算出同一个节点（键按 `person:local-owner`），`Key::is_about_you` 和算 id 用的是同一条规则，所以每个查「关于你」的地方（折叠、整理、名字的检查）都认得两个写法。别的伙伴 id 是别人。
- `sync_tests.rs` 对过：两台 Mac 从 `local-owner` 连上站点迁过去，按两种顺序同步，三端都只折出一个节点、id 就是原来的那个，迁移以前写的并入和拆出照样折得出来；迁移以前忘掉她对伙伴的心情，迁移以后站点那边的同样的行进来就是桩；迁移以前「忘掉关于伙伴的全部」（`subject:`），迁移以后站点那边的行进来也是桩；陌生人的旧文件页和别的伙伴 id 的页，在有东西的 Mac 上、在站点上都不收；没迁的 Mac、别的伙伴 id 的一端和迁过的 Mac、站点互相不同步（发和收都拒绝）；宿主出错留在日志里的、她自己受众里以别的伙伴 id 为 id 的心情行，发成桩、列在 `heldBack`，那边只收桩；空的 Mac 认了 Bob 文件的 id，再连 Alice 的账号被拒，Bob 的东西不会迁进 Alice 的账号，清空以后再连什么都不迁。

| 调用 | 输入 → 输出 |
| --- | --- |
| `partner.file` | `{here: {id?, linked?, audiences?, filed?, moving?}, header?}` → `{id, adopt?, filed?}`：`header` 是文件头里的伙伴 id，没有就是旧文件；`filed` 是空的一端照原样收了旧文件，调用方记下 |
| `partner.link` | `{here: {id?, linked?, audiences?, filed?, moving?}, theirs}` → `{id, from?, confirm?}`：`from` 是先要迁走的 id（只会是 `local-owner`）；`confirm` 是迁以前先问伙伴；`moving` 是正在迁去的 id：从 `local-owner` 的迁移开始写了、还没写完；`id` 和 `moving` 都给了而不一样是 `bad_input` |
| `partner.migrate` | `{rows, bodies?, ledger, from, to}` → `{rows, bodies?, ledger, moved?, clashes?, unread?}`：`from` 只能是 `local-owner`；`moved` 是信封或 body 变了、要写回的行；`clashes` 里后的那一行不在 `rows`、`bodies`、`moved` 里；`unread` 是核心读不了、照原样留下的节点 body 的行 |
| `partner.page` | `{header?, audience}` → `{}`：这个受众的页能不能放进头里写着伙伴 id `header`（没有就是没写）的文件：`personal:<伙伴 id>` 的页只能在写着那个 id 的文件里，写了伙伴的文件里没有 `personal:local-owner` 的页，几个人的 `personal:a,b` 按每一个人这样查，其余的随便。`sync::archive` 封文件、打开文件时按同一条查；一块一块封文件的宿主（经 FFI 的端）封每一页以前先问它。对照见 `crates/conformance/v1/partner/page.json` |
| `partner.mint` | `{at, random}`（`at` 是 Unix 毫秒，`random` 是 10 字节的 base64）→ `{id}` |

## 她的连接的帧（`link.*`）

「她的连接」的协议定义是 `shared/her_link_contract.json`。现在只有协议 2（2026-10-23 定，2026-11-05 起是唯一的版本）：hello 和 welcome 都写 2，说别的版本的一端直接以 `unsupported_protocol` 关掉，不回退；协议 1 只留在契约的 `history` 里。它让「她的连接」成为每台设备唯一保持的连接，在协议 1 的帧之外加了 `fact`、`hand`、`say`、`lease`、`log`、`peer`、`group`、`chat` 八个帧族（`group` 是心智在电脑上时，服务端把群里的新消息借给它想、再替它把话发到群里；群的日志仍只在服务端。`chat` 一样，借的是聊天软件上的私聊：对方不是伙伴时，电脑不落盘，那段私聊的日志也只在服务端），每一帧都带 `v`（帧格式版本，1 是规范 JSON 文本），不带的拒收。`lease`、`log`、`group`、`chat` 四族流不流，看 welcome 的 `sync`（`on`/`off`，站长开了同步她才是 `on`），不再看协议号：`off` 时两端都不发，收到就回 `sync_off`（契约的 `sync` 块）。结构见 Myriad 的 [ARCHITECTURE.md](https://github.com/Myriad-You/Myriad/blob/preview/docs/development/ARCHITECTURE.md)「Her link and her devices」。

`crates/myriad-her-link` 编译时读这份契约，按它判断一帧能不能发、能不能收，规则不会和契约漂移：信封字段、`v`、类型、`seq`／`ack`／`at`、可靠帧必须有 `id` 且符合 `idPattern`、其余帧不能有 `id`、正文的必填和可选字段、`oneOf`（例如 `facts` 和 `sealed` 恰好一个）、`maxItems`、发送方的角色、帧大小，以及密封字段的形状（`{suite, to, keyId, enc, ct}`，套件是契约里的那一个，`enc` 32 字节，`ct` 至少一个标签长）。协议 1 的帧在协议 2 的信封里照旧按它们自己的正文检查。HPKE 的封和开是各端自己的（用各自的钥匙），核心只给 `info`（`myriad-link/2 <t>`）和附加数据（规范 JSON `{from, t, to}`）的写法。

| 调用 | 输入 → 输出 |
| --- | --- |
| `link.check` | `{frame, roles?}` → `{accepted: {t, family, delivery, canonical}}` 或 `{refused: {code, detail}}`；`code` 是契约 `errorCodes` 里的一个；`roles` 是发送方的角色（`device`、`host`、`mind`、`server`），不给就不查 |
| `link.encode` | `{frame}` → `{text}`：要发的帧检查过后的规范文本；不通过是 `bad_input` |
| `link.call_receive` | `{action, version, for, deadlineAt, takenAt, offers, refused?, granted}` → `{verdict, code, version, deadlineAt}`：收到一个 `call.ask` 该怎么办（见下面「收到调用怎么判」） |
| `link.host_call_receive` | `{action, version, for, deadlineAt, takenAt, providing}` → `{verdict, code, version, deadlineAt}`：主机收到设备发上来的 `call.ask` 该怎么办（见下面「主机收到调用怎么判」） |
| `link.child_new` | `{capabilities, app: {name, version}, lineage?, hostEpoch?, offers?, coreCommit?, text?}` → `{state}`：子机的一个连接会话，还没连上（见「子机核心」） |
| `link.child_step` | `{state, now, event, text?}` → `{state, outputs, phase, hostCapabilities, mayPut}`：会话遇到一件事。`now` 是微秒；`event` 和 `outputs` 见「子机核心」。`mayPut` 是现在可以把字节 PUT 到 `transports.blobs` 的调用号：blob 动作的、没过期限、连接开着、这条连接的 `call.granted` 按这个版本批准；外壳只给这些调用 PUT（契约 `calls.seen`）。每次 PUT 前要再问一次：送一个 `"tick"` 事件，看这一步回答里的 `mayPut`。先 PUT，再 `callDone`（带 blob 名）：答完的调用不在手里了，`mayPut` 不会再列它。一直不被列出就等着，不 PUT，不答 done，也不要因为没被列出就自己答 `call_not_granted`（主人在设备上自己停掉或拒绝的，照常答 `declined` 或 `not_now`）：这条连接批准了就会列出；主机收回时会取消（blob 动作都是长调用）；到了期限，会话会交出停止 |
| `link.child_after` | `{close: {code?, reason?}}` 或 `{http: {status, body?}}`，可带 `attempt` → `{then: "reconnect" \| "stop", down}` 或 `{then: "forget", removal}`，带了 `attempt` 就多一项 `backoffMs` |
| `link.child_claims` | `{capabilities, reads}` → `{unread: [{capability, t}], idle, sends, takes}`：一端声明的能力里，主机可能发来而它不读的帧（`reads` 是它自己的代码处理的主机帧类型）；一端的测试断言 `unread` 是空的 |
| `conformance.host` | `{host?, event}` → `{host, text?, fault?}`：对照剧本的假主机走一步，给不用 Rust 的端演剧本用（见「她的连接：子机一侧的剧本」）；产品不调它 |

## 子机核心（`myriad-link-child`）：各端怎么接上她

新写一个端的作者先读 [`JOINING_HER_LINK.md`](JOINING_HER_LINK.md)：按一个端做多少事分层的路线图和最小接入清单。这一节和后面几节是它指过来的规则全文。

她只有一个主机，住在主机上。别的每一端都是子机：拨到主机，把这一端听到的、看到的送上去，把主机发下来的演出来。带主机核心的端（她的规则、记忆、判断）同时也带子机核心。子机核心是任何一端接上主机都要的那一小块，各端用同一份，不各抄一份：

- 握手（`hello`、`welcome`），报这一端的能力；
- 信封的编号和确认（`seq`、`ack`），心跳和超时；
- 可靠帧的待发箱：没被确认的，重连后同一个 id、新的编号再发；主机的可靠帧按 id 只交付一次；
- 回合：主人说的一句是一条可靠的 `input`，回复按序交付，断线后续传；
- 关闭码和升级被拒各意味着什么；
- 主机发来而这一端读不了的帧，把原因交给外壳（版本不齐看得见）。

它不带她的规则：只当子机的端链接 `myriad-link-child`、`myriad-her-link`、`myriad-canonical` 就够（25 个包）。它是纯的：不开套接字、不读时钟、不存东西。**外壳**（各端自己写的那一层）拥有套接字、时钟和凭据，把发生的事连同现在几点喂给它，照它交回的去做。主机在哪里、是不是总是同一个，是外壳的事：会话只知道「套接字起来了」「套接字没了」。

### 外壳做的事

```text
会话 = 新建(这一端的能力, app 名和版本, 上次 welcome 给的 lineage 和 hostEpoch)

循环：
    用设备令牌向主机发起 WebSocket 升级（路径是契约的 path，令牌的写法是契约的 auth）
    升级被拒   → 之后 = after(http 状态, 应答的 JSON)；跳到「之后」
    升级成功   → 做(会话.连上(现在))
    套接字开着时，这些事哪件先来做哪件：
        收到一段文本     → 做(会话.收到(文本, 现在))
        收到二进制       → 不交给会话（这条连接没有二进制帧，契约 encoding.text）
        每隔几秒         → 做(会话.到点(现在))          一个心跳里要有好几次
        主人说了一句     → 做(会话.说(回合 id, 文本, …, 现在))
        别的外壳事件     → 做(会话.对应的方法(…, 现在))
        套接字关了       → 会话.断开()；之后 = after(关闭码, 理由)；跳到「之后」
    之后：
        reconnect → 等 backoff(第几次重试) 再回到循环开头；网络恢复、机器醒来时立刻重试
        stop      → 不自动重连，告诉主人为什么，等主人重试
        forget    → 删掉凭据，不再连

做(输出们)：按顺序
    send(文本)     → 作为一条文本消息写进套接字
    deliver(交付)  → 交给界面、语音、形象……这一端自己的代码
    drop(原因)     → 关掉套接字，然后照「套接字关了」走
```

几条容易错的：

- 输出要按顺序做完，`send` 的文本原样发，不重新编码。
- 断线期间主人说的话照样交给会话：它留在待发箱，下次 `welcome` 之后自己发出去。外壳不自己排队。
- 回合 id、可靠帧的 id 由外壳造，要合契约的 `limits.idPattern`（字母、数字和 `_.:-`，1 到 64 个），每句话、每件事一个新的，回合和别的可靠帧之间也不重。id 造错了那句话不会进待发箱，会话当场交回一个 `unsent`（`t` 是 `input`、`speech.delivered` 或 `touch`，`code` 是 `bad_id`）。算造错的：不合写法；这个 id 已经给过别的话（或同样的话配着别的对话、别的图）；这个 id 正被另一种可靠帧占着。`unsent` 里的 `id` 就是外壳给的那个；外壳给的根本不是 id 时它是 `null`（会话不把不认识的东西原样说回来），这时外壳按自己刚才那次调用去对。外壳拿到 `unsent` 要告诉主人这句没发出去，换一个新 id 再交，不能当没事；原来用这个 id 的那一轮照旧，不受影响。
- 同一个回合 id、同样的话、同样的对话和图再交一次，算同一轮：不管它还在等、已经发了、已经答了还是被拒了，都没有输出，不会多发，也不丢。所以被拒以后想再问一遍，要用新的 id，那是新的一轮。`speech.delivered` 和 `touch` 只在还等着发的时候这样认；被确认以后同一个 id 再交会再发一次，由主机按 id 去重。
- 图带不带是在交这句话的时候定的，看上一次 `welcome` 里主机接受了没有 `images`（还没连上过就是没有）：没有就只留下话、不留图，之后在哪条连接上发出去都不带图，也不另外报。所以外壳交之前先看主机收不收图，不收就告诉主人：Rust 是 `Session::shows`，C 入口是每一步回答里的 `hostCapabilities` 里有没有 `images`。`hostCapabilities` 是上一次 `welcome` 里主机接受的能力：第一次 `welcome` 之前是空的，断线期间留着上一次的，新连接开始到它的 `welcome` 之间是空的。
- 只算当下的那几样（在场、播放进度、播放结束、触碰的评估、换装）连接没开时不留，交给会话也没有输出；这是有意的，连上以后外壳把现在的值再报一次。连接开着而交来的东西拼不成帧（该是对象的不是对象、id 不合写法、该有的 id 是空的）时，同样交回 `unsent`（`code` 是 `bad_frame` 或 `bad_id`，`id` 是 `null`）。主人说的话、说到哪了、一次触碰的结束是可靠帧，断着线也留着。
- 同一个会话的每一步要一个接一个做，不能并发：上一步的输出做完、状态换好，再做下一步。两处同时拿着同一份状态各走一步，编号就乱了。
- `lineage` 和 `hostEpoch` 是每次 `welcome` 交付里给的；外壳存下最新的，下次新建会话时传回。
- `deliver` 的 `unread` 是「主机发了一帧这一端读不了的」：只有类型（契约认识时）和原因码，没有内容。外壳记日志、提示版本不齐，自己控制频率（每帧来一次）。读不了的 `welcome` 会紧跟一个 `drop`。
- 读不了的帧照样算「听到了」：这条连接的确认是累计的（这一端发的每一帧都带着它听到的最大编号），所以主机会认为这一帧已经送达，可靠帧也不会重发。读不了的 `say` 不会以空话交给外壳，但主机并不知道它没被读到；让主机知道的路只有 `link.dropped`（两边都列了 `streams` 时）。
- 时间一律由外壳给。Rust 接口是毫秒（连接自己的单位）；经 C 入口是微秒（那里的规矩）。两边差一千倍，传错了不会报错：毫秒当微秒传，心跳和超时就全不对。

### 用 Rust 的端（桌面，Android XR）

直接依赖 crate，按提交钉住（和站点后端依赖别的 crate 一样）：

```toml
myriad-link-child = { git = "https://github.com/Myriad-You/myriad-core", rev = "<钉住的提交>" }
```

```rust
use myriad_link_child::{Output, Refusal, Session, contract};

let mut session = Session::new(contract(), CAPABILITIES, ("MyApp", "1.0"), lineage, host_epoch);
for output in session.connected(now_ms) {          // 套接字起来了
    match output {
        Output::Send(text) => socket.send_text(text),
        Output::Deliver(delivery) => ui.handle(delivery),
        Output::Drop(_why) => socket.close(),
    }
}
// 之后：session.received(&text, now_ms)、session.tick(now_ms)、session.say(…)、
// session.disconnected()；Session::after_close(contract(), code, reason)、
// Session::after_http(status, Refusal::read(&body).as_ref())；contract().timing.backoff_ms(attempt)。
```

要经另一种语言用它的 Rust 端（XR 经 UniFFI 给 Kotlin）在自己的库里包一层；一个程序里只能有一个 Rust 静态库，所以不另建。

### 经 C 入口的端（Swift：macOS、iOS）

会话是有状态的，而 C 入口的每个调用是输入的纯函数。所以状态由外壳拿着：每次把它连同发生的事交进去，拿回新的状态和要做的事。

```swift
var state = try core("link.child_new", [
    "capabilities": capabilities, "app": ["name": "MyApp", "version": "1.0"],
    "lineage": lineage, "hostEpoch": hostEpoch,       // 没有就不写
])["state"]

func step(_ event: JSON) throws {
    let out = try core("link.child_step", ["state": state, "now": nowMicroseconds(), "event": event])
    state = out["state"]                               // 成功才换；整个换掉，不要改它、不要读它
    for output in out["outputs"].array {
        if let text = output["send"].string { socket.send(text) }
        else if let delivery = output["deliver"].object { handle(delivery) }   // delivery["kind"]
        else if output["drop"] != nil { socket.close() }
    }
}
```

- 某一步失败（`bad_input` 之类）时没有新状态：留着旧的，不要清掉，也不要拿错误的回答去换。
- JSON 库把所有数都当双精度的端（把 3 写成 `3.0` 的那种），两个调用都带上 `text: true`。带了以后：状态改为一段 JSON 文本、装在字符串里交回，原样存着、原样传回，不要解码；`event` 里写成 `4.0` 的整数，核心先读回 `4` 再拼帧。原因：待发的帧的正文是原样留着、原样发出去的，而主机只从整数读计数，`"spokenChars": 4.0` 它不认。不带 `text` 的端要自己保证交进来的整数不带小数点，状态也不能经这种库解码再编码。`now`、关闭码这些调用自己的数，带不带 `text` 写成 `3.0` 都认（`now` 写成双精度时不能超过 2^53 微秒）。
- `event`：`"connected"`、`"disconnected"`、`"tick"`、`{received: 文本}`，以及外壳做的事：`{say: {turnId, text, sessionId?, rigState?, images?}}`、`{presence: body}`、`{observePlayback: {runId, upcomingText, rig}}`、`{endPlayback: {runId}}`、`{delivered: {id, body}}`、`{appraiseTouch: {touchId, touch, rigState?}}`、`{touched: {touchId, touch}}`、`{wear: {outfitId}}`、`{setCapabilities: [..]}`（下一次 hello 用）；主机调来的事：`{callDone: {callId, result, blobs?}}`、`{callFailed: {callId, code}}`、`{callProgress: {callId, phase, waiting?}}`、`{callPiece: {callId, piece}}`、`{callsLost: [{callId, action, version}]}`；这一端调主机：`{call: {callId, action, version, args, for, withinMs}}`、`{callCancel: {callId}}`；stream：`{streamState: {name, version, value}}`、`{streamEvent: {id, name, version, body}}`；会话不读的帧（见下面「会话不读的帧」）：`{took: [{link, seq}, …]}`、`{send: {t, id?, body, keep?, needs?}}`（也可以是一个数组，按给的先后发）。
- `outputs` 里每一项是 `{send: 文本}`、`{deliver: {kind, …}}` 或 `{drop: {why, …}}`。字段是 camelCase；没有值的字段是 `null`，不会缺。`phase`（`closed`、`greeting`、`open`）给界面显示连没连上用。`hostCapabilities` 是主机接受了这一端的哪些能力。
- `deliver` 按 `kind`（定义在 `crates/myriad-link-child/src/wire.rs`，Rust 的 `Delivery` 是同一批）：

  | `kind` | 字段 | 什么时候 |
  | --- | --- | --- |
  | `welcome` | `deviceId`、`host`、`lineage`、`hostEpoch`、`sync`、`partner` | 连上了。`lineage`、`hostEpoch` 存下来，下次新建会话时传回。`sync` 是 `on` 或 `off`：同步族在这条连接上走不走。`partner` 是伙伴的 id（一个 id，不是凭据），主机没说就是 `null` |
  | `accepted` | `turnId`、`runId`、`sessionId`、`duplicate` | 主机接了这一轮。`sessionId` 是这场对话，下一句带上它 |
  | `rejected` | `turnId`、`code` | 这一轮没送到她那里；`code` 是契约的 `errorCodes` |
  | `event` | `turnId`、`runId`、`sequence`、`event` | 回复的一个事件，按序、不重复 |
  | `end` | `turnId`、`runId` | 这一轮结束 |
  | `perform` | `turnId`、`runId`、`directive`、`live` | 她怎么演这一轮；`live` 有值时是说话过程中的修正 |
  | `perform_say` | `sayId`、`directive` | 她怎么演自己开口的那一句 |
  | `say` | `id`、`body` | 她自己开口说的一句（`body` 是 `say` 帧的正文），每个 id 只来一次 |
  | `mood` | `body` | 她的心情 |
  | `outfit` | `outfitId`、`rigAssetId`、`portraitAssetId` | 她在这一端穿哪一套 |
  | `wardrobe` | `outfits: [{outfitId, name, fullBody, wearable, rigAssetId, portraitAssetId}]` | 她的衣柜 |
  | `touch_reaction` | `touchId`、`reaction` | 她对这次触碰的反应 |
  | `conversations` | `sessions` | 最近的对话 |
  | `conversation` | `session` | 其中一场变了 |
  | `notice` | `body` | 一条通知 |
  | `call` | `callId`、`action`、`version`、`args`、`for`、`deadlineAt` | 主机要这一端做一件事，已经过了会话的检查。先把前三样写到盘上再做，做完用 `callDone` 或 `callFailed` 答一次 |
  | `call_settled` | `callId` | 主机收到这个调用的结果了（它的确认号盖过了 `call.result`）。到这时才把盘上那条 `callId` 划掉。主机没听到确认又问了一遍时，会话照原样再答，那一次被确认后会再来一个 `call_settled`：同一个 `callId` 可能来不止一次，划掉本来就是幂等的 |
  | `frame` | `t`、`id`、`seq`、`link`、`delivery`、`again` | 一帧会话不读的主机帧，交给开了口子的外壳（见「会话不读的帧」）。不带内容：就是外壳刚交给 `received` 的那段文本 |
  | `call_stop` | `callId`、`why` | 停下这个调用：`cancelled`（主机不要了）或 `timeout`（到期了）。会话已经替外壳答过主机 |
  | `call_accepted` | `callId` | 这一端调出去的长动作，主机接下了 |
  | `call_progress` | `callId`、`phase`、`waiting` | 它做到哪了；`waiting` 是 `true` 时主机在等主人 |
  | `call_piece` | `callId`、`sequence`、`piece` | 结果的下一段，按序、每段一次 |
  | `call_result` | `callId`、`outcome`、`result`、`code`、`blobs`、`here` | 它的结果，一次：`done` 带 `result`，`failed` 带 `code`，`unknown` 是主机不知道做没做。`here` 是 `true` 时是会话自己说的，一个调用最多一次：超时（`call_timeout`）、等着重发的调用在新连接上主机不再提供（`call_not_granted`）、等着重发时被外壳取消（`call_cancelled`）。主机的结果之后还来的话照样交付 |
  | `calls_forgotten` | `callIds` | 这些调用会话不再记着了：它们都在这一端报过结束、主机一直没有结果，而这样的留满了 64 个。主机的结果之后再来，只确认、不交付。这些 `callId` 不得再用 |
  | `stream_state` | `name`、`version`、`at`、`value` | 主机报的一个会变的值 |
  | `stream_event` | `id`、`name`、`version`、`at`、`body` | 主机报的一件事，每个 id 一次 |
  | `host_versions` | `body` | 主机自己的 `link.versions`：它的契约版本、核心、app、动作。给主人看、和自己的对照 |
  | `verdict` | `usable`、`stopped` | 主机读了这一端的版本后的结论（`link.verdict`）：`full`、`partial`（`stopped` 列出这条连接不带的东西）或 `refused`（主机随后关掉连接）。给主人看 |
  | `granted` | `actions`、`providing`，各是 `[{name, version}]` | 现在能调什么（`call.granted`）：`actions` 是这一端报的动作里主人批准了、此刻也授予的；`providing` 是主机自己的、这一端可以调的。以最新一次为准 |
  | `host_error` | `code` | 主机没收下这一端的某一帧，连接还在 |
  | `unsent` | `t`、`code`、`id` | 这一端的一帧没发出去，也不会再发。`id` 是外壳给它的 id（回合的话就是回合 id），不是可靠帧时是 `null`。两种来历：核心不肯发（太大之类，`code` 是核心的拒收码；是 `input` 的话那一轮就此结束）；外壳交来的拼不成帧（`bad_id`、`bad_frame`，什么都没留下，原来用这个 id 的那一轮照旧） |
  | `unread` | `t`、`code` | 主机的一帧这一端读不了（版本不齐）；`t` 在契约不认识这个类型时是 `null` |

- `drop` 的 `why`、`link.child_after` 里 `down.why` 是同一批：`network`、`silent`（没等到心跳或 welcome）、`behind`（外壳收下可靠帧太慢，等确认的满了，见「会话不读的帧」；重连即可）、`host_unavailable`、`no_owner`、`replaced`（同一设备的另一条连接顶替了）、`unsupported_protocol`（要更新）、`refused_handshake`、`host_moved`（多一项 `device`：她现在住的那台的名字或 `null`）、`host_frozen`（她在搬家）、`redirected`、`unsupported_site`、`removed`（多一项 `removal`）。`removal` 是 `revoked`、`owner_changed`、`token_unknown`。
- 状态是一段不透明的 JSON，只在进程里拿着就行（进程没了连接也没了）。它里面有主人说了还没被确认的话，所以要落盘的话，放在这一端放那些话的地方。落了盘的状态跨得过升级：契约管的那几项（协议号、能力名）恢复时按新的契约重写。里面的计数和时间都是不超过 2^53 的整数；`moodRevision` 是主机给的数，原样留着，不一定是整数。格式不对、数出了界、hello 里的东西不像样的状态是 `bad_input`，不会带着错的数往下走。`now` 也有界：早于纪元、或毫秒数超过 2^53 的是 `bad_input`，所以一步不会留下下一步不认的状态。
- 关闭和重连：`link.child_after`。套接字关了给 `{close: {code?, reason?}}`（两样都没有就给 `{close: {}}`），升级被拒给 `{http: {status, body?}}`（`body` 是主机答的 JSON，读不出来就不给）。带上 `attempt`（第几次重试，从 0 起），答 `reconnect` 时一并给出 `backoffMs`。`code` 写成字符串之类的是 `bad_input`，不会被当成不认识的关闭码。
- 状态里还留着最近答过的 64 个调用的结果（同一个调用再问时照原样答），结果大的话状态也跟着大；下面的数是没有调用时量的。
- **开销**（M 系列笔记本，release，状态出去再回来一次）：平常约 1 KB、0.03 到 0.04 毫秒；留满 64 个回合和 256 个已收 id 时约 33 KB、0.3 到 0.45 毫秒；最坏是断线时待发箱里压着带图的话，4 句各两张图约 1 MB、1.6 到 2.3 毫秒。最坏的情形只在重连后的头几步出现（发出去、被确认后就没了），断线期间没有帧进来。真要压低它，改法是把待发箱里的正文留在外壳、状态里只放 id，等有一端量出这确实是问题再做。

### 版本、调用和 stream（一端按能力名调另一端）

契约的 `calls` 是「一端能替她做的一件件事」的目录，`versions` 是两端互报版本，`streams` 是随时报的值和事。子机核心做其中连接这一层的全部：握手后报版本和能做的事、主机来调这一端、这一端去调主机、stream。真的去做那件事、问主人、这一端自己的授予，是外壳的。

- **报版本**：这一端在能力清单里列 `versions`，并说它跑的核心是哪一份：构建时用的 myriad-core 提交，40 位十六进制，就是这一端钉住的那个（Rust：`session.runs(abi, commit)`；C 入口：`link.child_new` 的 `coreCommit`，ABI 由核心填）。提交号不是 40 位十六进制时这一帧发不出去，外壳每次 `welcome` 后会拿到一个 `unsent`。主机也接受了 `versions` 的连接上，每次 `welcome` 之后会话发一次 `link.versions`（契约版本、核心、app、它会做的动作）。没说跑的是哪一份就不发。主机自己跑的是什么以 `host_versions` 交付，主机的结论以 `verdict` 交付。
- 说的 ABI 要是现在跑的这一份的：经 C 入口时每一步都由核心自己填，落盘的状态跨了升级也不会报旧的；用 Rust 的端从存着的状态恢复以后要再调一次 `runs`。存着的状态里的动作，恢复时按现在的契约重筛一遍。
- **丢了什么帧让主机看见**：这一端在能力清单里列 `streams`、主机也接受了的连接上，会话把读不了的帧报给主机（事件 `link.dropped`）：帧的类型（写法合规就照来的写，否则写 `unnamed`）和原因（契约 `dropReasons` 的四种，核心别的拒收码都归成 `bad_frame`），不带帧里的任何内容。同一种类型加原因每条连接只报一次（上一条连接上没被确认、带过来重发的那一种也算）；一条连接上按类型报的最多 32 种，再多的新类型记成 `unnamed`。连信封都不是、但带着类型的帧，按它的类型报。外壳那边照旧每次都拿到 `unread`。主机没列 `streams` 时只告诉外壳。这个事件的 id 是会话自己造的（`ld_` 开头），外壳不用为它做什么。
- 主机拒绝这条连接时（`verdict` 的 `usable` 是 `refused`），随后的关闭码是 `unsupported_protocol`。给主人的话以先到的 `verdict` 为准：是这一端和主机对不上，不一定是「站点该更新了」。
- **报能做的事**：列 `calls`，并给出这一端会做的动作（Rust：`session.offer(&[(name, version)])`；C 入口：`link.child_new` 的 `offers`）。只留契约目录里有、版本对得上、而且是子机做的（`by: child`）；别的不报。主机也接受了 `calls` 的连接上，每次 `welcome` 之后会话发 `call.offer`。主人批准了哪些、主机提供哪些，以 `granted` 交付。
- 报的是「会做」，不是「主人允许」：允许与否是主机那边按设备记的，以 `granted` 为准。

**主机来调这一端**（`call.ask`）。会话统一做掉的：

- 确认，并按 `callId` 去重：同一个调用重发过来，不会第二次交给外壳；已经答过的，照原样再答一遍。
- 只在两边都列了 `calls` 的连接上读；别的连接上的 `call.ask` 照不认识的帧放过。「这一端列了」看的是这条连接连上时 hello 里实际说的：外壳中途用 `setCapabilities` 改的是下一次 hello，这条连接上什么都不因此打开（`streams`、`versions` 同理）。
- 不该这一端做的，当场替外壳答掉，不打扰外壳：没报过的动作（`call_unknown`）、版本不对（`version_unsupported`，并说出这一端做的是哪一版）、这个动作不是给这个对象的（`wrong_audience`）、主机没说现在授予它（`call_not_granted`）、到的时候已经过期（`call_timeout`）。交到外壳手里的调用过了这几样；这一端自己的授予、勿扰、要不要问主人，仍是外壳的事。
- **授予只认这条连接上主机说的。** 每条新连接上，主机发来这条连接的第一个 `call.granted` 之前，到达的调用（包括主机重发的）先搁着：确认收到，但不交给外壳，也不答。契约也这样要求主机：每条连接上先发 `call.granted` 再发 `call.ask`，重发的也一样，而且只重发当时还授予的。`call.granted` 一到，逐个按它判：授予的交给外壳，没授予的答 `call_not_granted`。所以主人在断线期间收回的动作，重连后不会按旧的授予去做；主机重发的、子机没收到过的调用，也不会被误答成没授予。搁着的调用照样受自己的期限管（过期答 `call_timeout`），可以被取消（答 `call_cancelled`）；外壳没接过它，所以没有 `call_stop`。搁着时连接断了，它接着等下一条连接上主机的话。已经交到外壳手里的调用，之后主机把授予收窄了也照做完：授予管的是「调」的那一刻。授予只在两边都列了 `calls` 的连接上算数。
- 同一个调用还在做的时候又被问到（主机没收到上一次的确认）：只确认，不再交给外壳；长动作再说一次接下了。
- 期限：`deadlineAt` 是主机的钟。会话在每次 `welcome` 记下主机的钟比外壳给的时间快多少，之后按主机的钟算。比这个动作允许的最长时间还远的期限不拒，从收到那一刻起按最长时间截短（契约 `timing.callDeadlineMaxMs`，长动作是 `longCallMaxMs`；核心的 `call_deadline`），交给外壳的 `deadlineAt` 是截过的。到期还没答的，会话让外壳停下（`call_stop`，`why` 是 `timeout`）并替它答 `call_timeout`。连接断着也照算，所以断线时也要照常 `tick`。
- 长动作（契约里 `long` 的）一交给外壳，会话就发 `call.accepted`。
- 主机取消（`call.cancel`）：让外壳停下（`call_stop`，`why` 是 `cancelled`）并答 `call_cancelled`。
- 结果是可靠帧，没被确认就留着，重连后再发。

外壳做的：

- 拿到 `call` 交付后，**先把 `callId`、`action`、`version` 写到盘上，再开始做**。做完交回一次：`call_done`（带结果的字段，大块数据先传到主机、这里只带它的 id）或 `call_failed`（契约 `calls.failCodes` 里的一个：主人在设备上拒了或没理是 `declined`，勿扰是 `not_now`，这一端自己的授予不让是 `call_not_granted`，出错是 `internal_error`）。答完**不要马上划掉**盘上那一条：等 `call_settled` 交付（主机收到结果了）再划。原因：结果是可靠帧，交回以后可能还没到主机进程就没了；这时盘上要是已经没有这一条，而会话的状态又没落盘，主机重发的调用会被新会话当成新的，再交给外壳做一遍。留到 `call_settled`，重启后它照常经 `callsLost` 交回，会话答 `unknown`，不会做两遍。会话替外壳答掉的（`call_stop` 之后）同样等 `call_settled` 再划。
- 结果不合契约里这个动作的字段时，会话交回 `unsent` 并替外壳答 `internal_error`，主机不会干等。
- 长动作做到哪了用 `call_progress`（阶段名，不是内容；在等主人时 `waiting` 给 `true`），分段的结果用 `call_piece`。这两样只在连着时发，断线时不留；分段的序号照数，主机从序号的空档看得出丢了几段。
- 拿到 `call_stop` 就停下。之后再对这个调用说什么，会话都不发，交回 `unsent`。
- 回合 id 和别的可靠帧的 id 不要以 `.result` 结尾：那是调用的答复用的，会话不收。
- 进程重启后、从落盘的状态接着用时（不是 C 入口每一步传回的那一份），先 `disconnected`，再做别的：存下来时那条连接已经没了，它上面的授予不能接着用。
- **进程重启后**，把盘上还没划掉的那些交回会话（Rust：`session.lost(&[(callId, action, version)])`；C 入口：事件 `callsLost`）。会话对每一个答 `unknown`（「不知道做没做」，这是实话），以后主机用同一个 `callId` 再问、再取消，都照答 `unknown`，不会再交给外壳做一遍。会话的状态是不是留着都一样：留着的状态里它还算「在做」，交回以后才改成 `unknown`。要在连上之前交回：连上以后主机重发的调用先到的话，一个新建的会话不认得这个 id，会把它当新的交给外壳。没有例外：只读的动作也一样。主机要不要再看一次，是它用新 `callId` 做的新决定。
- 一句话的次序：**先写后做，主机收到了再划；重启先交回，再连。**

**这一端去调主机**（`call.ask` 往上发）。外壳给出 `callId`（自己造，最多 57 个字符）、动作、版本、参数、给谁的（`for`）和「多久之内要答复」，会话做其余的：

- 只调主机在这条连接上说过它提供的（`call.granted` 的 `providing`，动作和版本都要对上），而且只在连着、两边都列了 `calls` 的时候。不调的当场交回 `unsent`：没连着是 `call_unavailable`；主机没说提供是 `call_not_granted`；契约没登记的动作是 `call_unknown`；不是给这个对象的是 `wrong_audience`；`callId` 已经用过（是别的调用、别的帧，或它的结果已经来过）是 `bad_id`；还有核心的拒收码，比如参数不合这个动作的字段。`callId` 每次调用造一个新的。
- 发出去还没被确认、连接就断了的调用，不会一连上就重发：它等新连接上主机说了提供什么（`call.granted`）。还提供，就用同一个 id、同一个期限再发；不提供了，会话交回 `call_result`（`failed`、`call_not_granted`、`here` 是 `true`）；万一主机其实收到过它，主机的结果之后还来的话照样交付，那才是实际发生的。没列 `calls` 的连接上它不发，接着等。每次 `welcome` 之后，等到 `granted` 交付再发起新的调用。
- 期限（`deadlineAt`）一律按主机的钟写：会话拿外壳给的时间加上最近一次 `welcome` 记下的钟差。这一帧自己的时间（信封的 `at`）仍是外壳给的时间，不换。钟差每条连接只在 `welcome` 时校一次；一条连接开着的期间设备的钟漂了或跳了，两边的期限就差那么多，到下一次 `welcome` 才校回来。
- 「多久之内」超过这个动作允许的最长时间（契约 `timing.callDeadlineMaxMs`，长动作是 `longCallMaxMs`）时，会话把期限截短到最长时间，照发，不拒。主机收到后也按同一个最长时间截，所以两边守的是同一个期限。
- 回来的东西：`call_accepted`（长动作主机接下了）、`call_progress`、`call_piece`（分段的结果，按序、每段一次；丢了的段不补，整个结果仍在最后）、`call_result`（一次）。
- 期限过了一分钟还没有答复，会话自己交回一个 `call_result`（`failed`、`call_timeout`、`here` 是 `true`），只一次。之后主机的结果要是还来，照样交付：那才是实际发生的。任何一端都不自己再调一遍。
- 不要了就 `callCancel`。每次都有明确的回话，分四种：
  - 这个调用的帧还在等着重发（发出后没被确认连接就断了；这时没连着，或新连接上主机还没说提供什么）：会话把它撤掉，再也不发，并交回 `call_result`（`failed`、`call_cancelled`、`here` 是 `true`）。主机万一在上一条连接上其实收到过：长动作，会话在下一条带 `calls` 的连接上、`call.granted` 之后补发一个 `call.cancel` 让它停下；不是长动作的不发。主机的结果之后还来的话照样交付。
  - 帧已经在这条连接上发出、或主机已经确认，而且是长动作：会话发 `call.cancel` 让主机停下，结果照样会来。帧还没被确认的话，会话同时把它撤掉，免得连接一断它又被重发；并在下一条带 `calls` 的连接上、`call.granted` 之后再补发一次 `call.cancel`。这时没连着（或连接没列 `calls`，或补发的那一次还在等这条连接的 `call.granted`）就不发，交回 `unsent`（`t` 是 `call.cancel`，`code` 是 `call_unavailable`）：连上以后再取消一次。
  - 帧已经发出，但不是长动作：取消不了（契约只对长动作讲取消）。会话如实交回 `unsent`（`call.cancel`、`call_sent`），结果来了照样交付。今天主机提供的动作都不是长动作。
  - 这一端已经报过它结束了、现在也没有什么可以告诉主机的：`unsent`（`call.cancel`、`call_ended`）。不是这一端问着的调用：`unsent`（`call.cancel`、`bad_id`）。
- 这一端问出去的调用，它的进展和结果在哪条连接上来都收（包括没列 `calls` 的连接）：那是这一端自己问过的那一次的结果，收下不打开任何别的东西，不收反而会丢。主机来调这一端的（`call.ask`、`call.cancel`）才只在两边都列了 `calls` 的连接上读。
- 记着的调用有上限。在这一端报过结束（超时、没授予、取消）而主机一直没有结果的，最多留 64 个；再多，最老的被放掉，外壳拿到一次 `calls_forgotten`（带被放掉的 `callId`）。被放掉的，主机的结果之后再来只确认、不交付。所以「主机的结果还来的话照样交付」只在这 64 个之内成立。
- **`callId` 不得重用。** 会话拦得住的会拦（还问着的、结果来过且还记着的，交回 `bad_id`），但它记的是有上限的：被放掉的调用、结果的 id 掉出了记着的 256 个之后，同一个 `callId` 再用会被当成新的调用发出去。每次调用造一个新的 id，是外壳的责任。

**stream**（`stream.state`、`stream.event`）。只在两边都列了 `streams` 的连接上：

- `streamState`：报一个会变的值的最新样子。连着才发，断线时不留。
- `streamEvent`：报一件发生的事，可靠帧，`id` 由外壳造。没有带 `streams` 的连接时它等着，等到有了再发。
- 等着被确认的事件最多留 256 个（连同会话自己报的 `link.dropped`）。再来一个时，最老的、还没在这条连接上发出的那个被放掉，外壳拿到 `unsent`（`t` 是 `stream.event`，`code` 是 `too_many`，`id` 是被放掉的那个；会话自己报的 `link.dropped` 被放掉时 id 以 `ld_` 开头）。256 个全都已经在这条连接上发出、只等确认时，放掉的是新来的这个；新来的要是会话自己的 `link.dropped`，这一条就不报了，也不告诉外壳。这个数的依据：契约登记的子机事件是 `link.dropped` 和 `log.refused`。`link.dropped` 一条连接上最多报 32 种，256 是八条连接都没被确认的量；它也等于一端记着的已收 id 的个数。`log.refused` 是外壳发的，一批里每个行理由一条，最多六条，整批不收时只有一条；它跟着主机发来的批走。站点在不分页的连接上不把被拒的批原样再发（没进展就不重发）；分页的连接上只关掉那一页，下一轮不带 `after` 的 `log.vector` 会再要到同样的行，外壳又报一轮，频率跟着这一端发 `log.vector` 的次数走，256 仍够。主机要是一直重发同一批，老的事件会被挤掉。以后登记了更频繁的事件，按它的频率和一次断线的时长重估。
- 主机报来的，只有契约登记了名字和版本、而且是主机发的才交付（`stream_state`、`stream_event`）；别的放过，事件照样确认。契约今天登记的事件都是子机发的（`link.dropped`、`log.refused`）；主机发的值只有 `names.readings`。
- **`names.readings`**（`stream.state`，主机发，`for: own`）：她学到的名字读法，主机的整张表，`{readings: [{written, lang, reading}]}`。主机在 welcome 之后发一次，以后每次变了再发；只有最新的值算数，所以子机拿到哪张就只留哪张，不在表里的读法当作已经忘了。核心查每一条：只有这三个字段，`written` 1 到 24 个字，`reading` 1 到 48 个字，都不能全是空白，`lang` 是 `zh`、`ja`、`en` 之一，同一个 `written` 同一个 `lang` 至多一条，不合的整帧拒收（`bad_frame`）。整张表放不进一帧（`limits.maxFrameBytes`）时，主机不发、留着上一次发的，不发半张：子机会把没发到的当成忘了。子机只在交给自己声音的文字里用 `reading` 换 `written`，屏幕上的字、字幕、口型都照原文。不带谁教的、在哪里学的。
- `link.dropped` 是会话自己报的，外壳不能用 `streamEvent` 发它。

### 会话不读的帧：交给外壳，外壳的帧代发

会话只读一部分主机帧（`Session::READS`：握手、心跳、一轮对话、`say`、`mood`、`perform`、`notice`、换装、对话列表，以及 `call.*`、`stream.*`、`link.*`）。别的帧（记录同步的 `log.*`、`nodes`、`proposals`、`act.request`、借出的对话等）它不读，也不打算逐族做进来。一台电脑上的端要用这些帧，开一个口子：收的原样交给外壳，发的由会话代为编号。

**哪种帧走哪条路：**

| 帧 | 收 | 发 |
| --- | --- | --- |
| 会话自己管的：`hello`、`ack`、`ping`、`pong`、`input`、`run.resume`、`presence`、`playback.observe`、`playback.end`、`speech.delivered`、`touch`、`touch.appraise`、`outfit.wear`，和整个 `call.*`、`link.*`、`stream.*` | 会话读 | 各有自己的事件；经口子发会被拒（`owned`） |
| `READS` 里的其余主机帧（`welcome`、`run.*`、`say`、`mood` 等） | 会话读，各有自己的交付 | 不是这一端发的（`not_sender`） |
| 契约里别的帧 | 口子：`frame` 交付 | 口子：`send` 事件 |
| 只有服务器发的（`from` 是 `server`），和主机发的、不在同步族里的 | 口子：`frame` 交付 | 拒（`not_sender`） |

**开口子。** Rust：`session.passes(true)`；C 入口：`link.child_new` 的 `passthrough: true`。不开的端：会话不读的帧算进确认号，外壳每次拿到一个 `unread`（`code` 是 `unknown_frame`），两边都列了 `streams` 的连接上再用 `link.dropped` 报给主机（一种类型每条连接一次）。以前是不声不响地放过。

**收。** 过了核心的帧检查、会话又不读的主机帧，交付 `frame`：类型、id、它在这条连接上的序号 `seq`、这是会话的第几条连接 `link`、契约里这类帧的送达方式 `delivery`。内容不在交付里：就是外壳刚交给 `received` 的那段文本，外壳自己读（一次 `received` 最多出一个 `frame`）。没过检查的照旧只有 `unread`。

几条边上的事：

- 收的方向不查这类帧该谁发。主机发来本该子机发的类型（`hello`、`input` 之类）也会当成 `frame` 交出来；外壳收到这种类型应当忽略（可靠的照样 `took`，免得卡住确认号）。
- `welcome` 之前来的帧不交付，但算进确认号。会话自己读的 `say` 也是这样；按契约主机在 `welcome` 之前不发别的。
- 这一端发出的确认号在一条连接上只增不减，主机的序号倒着来也一样。同一个序号下来了两个 id 不同的可靠帧，算两帧，各交一次、各确认一次。
- `link` 从 1 数。只有一种情况是 0：状态是升级到带口子的核心之前存下的，而且存的时候连接开着。这时 `took` 照样用 0 确认。

**确认号说的是「到这个号为止我都了结了」。** 会话读的帧读完就了结；`delivery` 是 `reliable` 的 `frame`，要外壳说收下了才了结；别的 `frame` 交出去就了结。

- 外壳收下后交事件 `{took: [{link, seq}, …]}`（Rust：`session.took(&[(link, seq)], now)`），可以一次多个，可以不按顺序。确认号走到「最小的没了结的号」之前；它往前走了，会话当场发一个 `ack` 帧（一次 `took` 最多一个）。没往前走就什么都不发，这是正常的。
- **卡确认号的帧必须尽快了结。** 确认号是累计的，所以一帧没确认，排在它后面的帧的确认全被它卡住（队头阻塞）。落库这类慢操作要么足够快，要么先落一个轻的「已收下」记号就确认，再异步处理。
  - 最要紧的例子：`chat.lend`（借出的私聊）要等这一端确认才算数，确认前连接断了它会还回站点，那一段可能被站点再处理一次。一批慢的 `log.rows` 排在它前面没确认，就会把它的确认一起卡住。
  - 主机那边不会因此出事：站点对确认号落后的子机不断开、不定时重发、不按积压丢（站点线 2026-11-17 只读核实）。代价是它后面的可靠帧（`say`、`call.ask`）主机清不掉，下一条连接上会重发；会话按 id 去重，不会做两遍。
- 没确认就断线：主机没看到盖过它的确认号，重连后按契约重发（同一个 id、新的序号），会话再交一次。所以外壳要按 id 去重。确认过的 id 会话也记着（256 个），主机之后再重发只确认、不再交。
- **例外：靠外壳的回话才算送达的帧。** `lease.grant`、`lease.deputy` 对列了 `deputy` 的端不看确认号，看外壳回的 `lease.taken`（契约 `lease.taken`；核心的 `TAKEN_BY_ANSWER`）。这种帧再来，说明主机没听到上一次的 `lease.taken`：会话照样确认，并且**再交给外壳一次**，交付里 `again` 是 `true`。外壳再回一次 `lease.taken`；不用 `took`（它早就算数了）。所以这两种帧外壳要做两件事：`took`，和用 `send` 发 `lease.taken`。别的帧 `again` 都是 `false`。
- `seq` 每条连接从 1 重来，所以确认要带 `link`：断线重连后，上一条连接的号确认不了这一条连接上的帧。不是在等确认的号（确认过了、上一条连接的、没交过的）交回 `unsent`（`t` 是 `ack`，`code` 是 `bad_id`）。断开和连上时，等确认的号全部清掉。
- 等确认的最多 256 个（`Session::KEPT_PASSING`，和待发箱的上限分开计）。满了以后再来一个可靠帧：不交付、不算进确认号，外壳拿到 `unread`（`too_many`），随后是 `drop`（`why` 是 `behind`）：关掉套接字，照常重连。主机没看到这些帧的确认，下一条连接上该重发的会重发；`log.rows` 主机不主动重发，由外壳重新发 `log.vector` 接着要。
- 不想走到那一步：**等确认的帧多了，就放慢读套接字。** 套接字是外壳的，读得不比收下的快，主机自然被压住，永远到不了 256。两边都列了 `log.pages` 的连接上，主机答一条 `log.vector` 一次最多发一页（契约 `limits.logPageBatches`，16 批），外壳收完一页再要下一页，到不了上限。没列的连接上，站点对一条 `log.vector` 会把缺的行一次分批发完、不等确认（每批不超过约 192 KiB），落后很多时一口气能超过 256 批。

**发。** 事件 `{send: {t, id?, body, keep?, needs?}}`（Rust：`session.pass(t, id, body, keep, needs, now)`）。会话编号、填确认号、过核心的帧检查、写成规范文本。发出的先后就是交来的先后；重连后等着的帧排在 `link.versions`、`call.offer` 之后，按原来的先后发。

**谁负责重发，只有一条规则：帧在会话的待发箱里，重发归会话；不在，归外壳。一帧属于哪一种，在交来的那一刻说定，之后不变。**

| 契约里这类帧是 | `keep` | 连着时 | 没连着时 | 重发 |
| --- | --- | --- | --- | --- |
| `reliable` | 不写或 `true` | 发出，留在待发箱 | 收下、排队，`welcome` 后发 | 会话：没被确认就留着，重连后同一个 id 再发 |
| `reliable` | `false` | 发出，不留 | 不收，`unsent`（`link_down`） | 外壳：会话什么都不留、不重发，它被没被确认也不告诉外壳 |
| 别的 | 不能写 `true` | 发出，不留 | 不收，`unsent`（`link_down`） | 没有重发 |

- `keep: false` 给外壳自己有落盘发件箱的帧、和丢了能从别处补回来的帧用（比如 `log.rows`：每次 `welcome` 后两边重新对 `log.vector`）。这样大块内容不压在会话的状态里每一步来回搬。它到没到，看主机的应用层回话；要重发就用同一个 id 再交一次，会话不记它的 id，不会当成重复。
- `needs` 是一个能力名：主机在这条连接的 `welcome` 里没接受它，这一帧就不发，交回 `unsent`（`not_accepted`）。能力名由外壳给，会话只拿它和 `welcome` 的能力比。
- 留着的帧和 stream 事件合用 256 的上限，满了放掉最老的、还没在这条连接上发出的，交回 `unsent`（`too_many`）。256 个全都已经在这条连接上发出、只等主机确认时，不收的是新交来的这一帧（同样是 `too_many`）：主机安静的时候要到它下一帧或下一次心跳才带确认号，所以一个心跳里一口气交 256 个以上要留着的帧会碰到。
- 交回的 `unsent` 里，`t` 只在它是契约认得的类型时照原样写；不认得的一律写 `unnamed`，不把交进来的东西原样说回去。
- 没连着时交来、排着队的帧，由下一个 `welcome` 说了算：那条连接上不能发的（同步关着、能力没被接受）当场放掉并告诉外壳，不留到再下一条连接。

不发的一律交回 `unsent {t, id, code}`：

| `code` | 什么时候 |
| --- | --- |
| 核心的拒收码（`bad_frame`、`bad_id`、`too_large`、`too_many`、`unknown_frame` 等） | 帧检查没过；`keep: true` 写在不可靠的帧上、`needs` 不是一个名字，也是 `bad_frame` |
| `owned` | 这类帧归会话自己管（上表第一行） |
| `not_sender` | 这类帧只有主机那一侧发 |
| `sync_off` | 同步族（契约 `sync.families`）的帧，而这条连接的 `welcome` 说 `sync` 是 `off` |
| `not_accepted` | `needs` 说的能力主机没接受 |
| `link_down` | 连接没开，而这一帧不留 |
| `passthrough_off` | 这一端没开口子。没开口子的端也不能经它发：主机对这些帧的回话它收不到 |

这些码是这一端本地的，不上线；`owned`、`not_sender`、`not_accepted`、`link_down`、`passthrough_off` 不是契约的错误码。

核心的帧检查不看「这一端现在持没持笔」（会话调检查时不给角色，`crates/myriad-link-child/src/frames.rs`）：`mind` 发的帧（`chat.say`、`group.say`、`lease.yield` 等）经口子照发，该不该收由主机判断。

### 收到调用怎么判（`link.call_receive`）

收到一个 `call.ask` 是做、是先搁着、还是答掉，判定只有一处：`myriad_her_link::call_receive`。子机核心的会话调它；自己写连接的端（不经会话）经 C 入口的 `link.call_receive` 调它。两边不会分叉。

输入：

- `action`、`version`、`for`、`deadlineAt`：`call.ask` 里的。
- `takenAt`：这一端收下它的时刻，主机的钟，毫秒。
- `offers`：这一端会做的动作，`[{name, version}]`。
- `refused`：这一端会做、但这一端自己的授予现在不让的（主人在设备上把它关了），可以不给。关着的动作照样在 `call.offer` 里报：契约说报的是「能做」，不是「主人允许」。
- `granted`：主机在这条连接上说过授予的（`call.granted` 的 `actions`）；还没说过就是 `null`。这个字段每次都要写：漏了的话每个调用都会被一直搁着，所以漏写算输入有误。
- 数都不超过 2^53。同一个动作在 `offers`、`refused` 里按「问的那一版」找；这一版哪边都没有，才按版本不对算。

输出：`verdict` 是 `hold`（先搁着：不做也不答，等这条连接的 `call.granted` 到了带着它再问一次）、`do`、或 `fail`（`code` 是契约 `calls.failCodes` 里的一个；别的时候 `code` 是 `null`）。`version` 是答复里写的版本：一般是问的那一版，`version_unsupported` 时是这一端做的那一版。`deadlineAt` 是这个调用守的期限，超过这个动作允许的最长时间的已经截短（从 `takenAt` 起算）。搁着的调用之后再问时，把上次给的 `deadlineAt` 交回来：它只会不变或更短，不会变长。

判的顺序：

1. `offers` 和 `refused` 里都没有这个动作：`call_unknown`。
2. 有，但版本不是问的那一版：`version_unsupported`。
3. 这个动作不是给 `for` 说的对象的：`wrong_audience`。契约里根本没登记这个动作（虽然 `offers` 里写了）：`call_unknown`。
4. `granted` 是 `null`：`hold`。前三样在主机说话之前就答，因为不管授予什么它们都不会变。
5. 在 `refused` 里，或不在 `granted` 里：`call_not_granted`。契约这个码本来就包两种：主人没在这里批准，或这一端自己的授予不让。同一个动作同一版既在 `offers` 里又在 `refused` 里时，按 `refused` 算。
6. `takenAt` 已经到了期限：`call_timeout`。
7. 否则 `do`。

它只管判。去重（同一个 `callId` 再来）、搁着的调用存在哪、到期叫停、结果的可靠送达，会话里有现成的；自己写连接的端要自己做。对照例子在 `crates/conformance/v1/link/call_receive.json`，每种答法至少一条。

### 主机收到调用怎么判（`link.host_call_receive`）

设备也会调主机（`call.ask` 往上发）。主机收下时照同一套规则判，只是站在主机这边：`myriad_her_link::host_call_receive` 把主机的情况交给 `call_receive`，规则不另写一份。

- 输入：`action`、`version`、`for`、`deadlineAt`、`takenAt` 同上；`providing` 是主机在这条连接上说提供的（`call.granted` 的 `providing`），`[{name, version}]`，每次都要写，什么都不提供就给空列表。同一个动作写了几版时，和 `offers` 一样先按「问的那一版」找，在就不看列的先后；问的那一版不在时答 `version_unsupported`，`version` 写列在最前的那一版。
- 主机就是授予的一方：它提供的就是它会做的、也是授予的，所以永远不会 `hold`。
- 设备的动作、契约没登记的动作，即使写在 `providing` 里也不算主机的：`call_unknown`（第 1 步）。
- 契约里登记由主机做、这条连接上没提供的动作放进 `refused`，算主机会做但现在不让。判的顺序还是 `call_receive` 的：先第 2、3 步判版本和受众（问的版本契约里没有答 `version_unsupported`，不是给这个对象的答 `wrong_audience`），再第 5 步答 `call_not_granted`，最后第 6 步期限。对照例子在 `crates/conformance/v1/link/host_call_receive.json`。

### 能力清单要是真的

能力清单由这一端自己传入，说了什么主机就按什么发。每一端要有一道测试：声明的每项能力带来的每种下行帧，这一端都有处理代码。

- Rust：`myriad_link_child::capabilities::unread(声明的, |t| 这一端读不读 t)` 必须是空的。「读不读」要一直算到外壳：从 `Session::READS`（会话会交付的帧类型）里去掉外壳拿到交付却什么都不做的。
- C 入口：`link.child_claims`，断言 `unread` 是空的。
- `idle` 列出声明了也不起作用的：主机今天不读的（`rig`、`voice.out`、`panel`、`pi`、`cua`），和少了搭档的（`reminders` 要有 `notify`，`cards` 要有 `conversations.live`）。
- 这张「能力带来哪些帧」的表在 `myriad-link-child` 的 `capabilities` 里，是照契约的描述和主机今天的开关写的，还没进契约。

会话今天读的下行帧是 `Session::READS` 那些（握手、回合、`perform`、`mood`、`say`、`outfit`、`wardrobe`、`touch.reaction`、`conversations`、`conversation`、`notice`、`error`，以及 `link.versions`、`link.verdict`、全部 `call.*` 和 `stream.*`）。电脑上才有的那些（`act.*`、`proposals`、`nodes`、`experience.*`、`moment.*`、`now.*`、`card.*`）它还不读：声明了这些能力的端，`unread` 会把它们列出来。

### 测自己

照「她的连接：子机一侧的剧本」把每份剧本演给自己的子机：Rust 的端实现 `ChildEnd` 调 `play`；别的端照 `play` 的走法自己走剧本，假主机的每一步问 `conformance.host`（那里的 `now` 是剧本的时间，毫秒：`T0` 即 1760140800000 加上这一步的 `at`；喂给 `link.child_step` 时换成微秒）。本仓库的测试里有一个只经 C 入口的子机（`crates/myriad-core-ffi/src/tests/link.rs` 的 `AcrossTheEntry`）把每一份都演过，可以照着写。

## 授予和听众（`grants.*`、`audience.*`）

权限分三层：能力声明的、用户批准的、宿主在运行时授予的；只有授予决定行为，声明、批准、提议和计划都不算。站点上，站点自带能力（不含 Tapp、不含设备）的「批准」这一层就是按账号角色给的权限：管理员是全部，其他人是角色权限配置给这个角色的那些（`load_permission_config_on` 加 `TappPermissionService::check`，由后端 `services/agent/agent_footer.rs` 调用），旁边没有逐个能力的批准；心跳（user 0）沿用站长的角色。同一文件的 `get_user_permissions` 每次调用都由它算出授予层：站点候选全集按角色的批准缩小，只有操作站点自己页面的那几项（`host_agent_permission`）不经角色配置、照样保留；Agent 模块只对管理员可见而账号不是管理员时、或角色/可见性/配置读不出时为空。只有这个授予决定行为。她自己发起的 Work 另有个人自治授权，每次检查都按「现在授予的」重新过滤，并受认领时的上限（cap）约束。规则在 `myriad_agent_rules::grants`，从站点后端的 `consciousness/grant.rs`、`consciousness/dispatch.rs` 搬来；一条记忆能在谁面前说（听众）在 `myriad_agent_rules::memory::audience`，从后端 `memory/unified.rs` 的 `admits`、`audience_admits` 搬来。

`actor` 是 `{id, personal}`：宿主对行动者的 id，和宿主认不认这是一个人（心跳、system 身份不是）。授权是 `{actor, allowed, revoked}`；`grant` 不给或 `null` 是没有。`cap` 不给或 `null` 是没有上限。列表保持被缩小的那个列表的顺序和重复（授权的 `allowed`、`granted`、`required`），按集合读就是原生的 `Set`。输出是值不是句子，提示文字各端自己写。

| 调用 | 输入 → 输出 |
| --- | --- |
| `grants.granted` | `{declared, approved, runtimeAllowed}` → `{granted}`：三层的交，按 `approved` 的顺序；批准了没声明的名字丢掉，不授予 |
| `grants.effective` | `{granted, cap?}` → `{effective}`：上限之内的授予；上限只缩不扩 |
| `grants.check` | `{actor, grant?, granted, cap?, required}` → `{outcome: "allowed"}`、`{outcome: "autonomy_withdrawn"}`（有上限而授权已撤回、或上限内什么都没授予）或 `{outcome: "missing", missing}`（按 `required` 的顺序列出全部缺的；站点只报第一个） |
| `grants.autonomy` | `{actor, grant?, granted}` → `{verdict: "require_user_review"}` 或 `{verdict: "allow_personal_work", granted}` |
| `grants.may_enter_work` | `{actor, grant?, granted, source}` → `{mayEnter}`；`source` 是 `user` 或 `autonomy` |
| `grants.cap_still_allows` | `{actor, grant?, granted, cap?}` → `{allows}` |
| `grants.claim` | `{actor, source, grant?, granted}` → `{cap}`：认领用的上限，`null` 是留给用户 |
| `grants.prepare` | `{actor, requested, granted, candidates}` → `{grant}` 或 `{refused: "heartbeat_identity" \| "empty_after_filter"}`；空请求取 `granted` 里在 `candidates`（宿主自己的候选表）中的 |
| `grants.revoke` | `{grant, personal}` → `{grant}`（`revoked: true`，名字保留）或 `{refused: "heartbeat_identity"}` |
| `audience.admits` | `{learned, present}` → `{admits}`；听众是 `{venue: "private", members}`、`{venue: "group", group, members}` 或 `{venue: "own"}`（她自己的，不带 `members` 和 `group`），`members` 是宿主的 id（字符串）。学到时是 `own` → 任何现场都收；现场是 `own` → 只收学到时也是 `own` 的。字段值为 `null` 与不写相同：`own` 带 `members: null` 或 `group: null` 照收，带非空的 `members`、`members: []` 或任何 `group` 仍是 `bad_input`；私聊和群的 `members: null` 当作没写 `members`，是 `bad_input`，私聊的 `group: null` 当作没写、照收，群的 `group: null` 当作没写 `group`、是 `bad_input` |
| `audience.own_said` | `{present}` → `{audience}`：她在 `present` 面前说的自己的话（`own_said::SOURCE`）存在哪个听众下（`own_said::kept_for`）：在群里说的存成 `{venue: "own"}`，哪里都能想起；在私聊里说的存成同一个私聊听众，只在那个私聊想起（主人 2026-11-21 定）；私聊听众没有 `members` 时存下的行哪里都想不起，端应给出在场的人 |

- **谁算一个人、空请求取哪些候选，由调用方给。** 站点是 id 大于 0（心跳是 0），原生是不空且不是 `system`；候选表站点是 `max_user_agent_permissions`，原生另把 `mcp.` 开头的都算进去。规则只用调用方给的 `personal` 和 `candidates`。
- **她自己的记忆哪里都能说，授予永远三层求交。**（主人 2026-10-27 定，都照原生现状）她自己的记忆（`own`）任何现场都收，原生 `Audience.admits` 一直如此；站点原来在 `admits` 之外另走自己的查询，以后 `own` 行也交给 `audience.admits`。`grants.granted` 每次都是 `declared ∩ approved ∩ runtimeAllowed`，批准超出声明的丢掉，照原生 `PermissionState.granted`；站点 Tapp 原来在安装、更新时从声明里选出批准、运行时不再与声明求交。
- **两端不一致的，核心不答。** 存储里没记成员的旧记忆怎么读（站点当作它那个人的）、群 id 截多长，留在各端。

## 她的节点（`nodes.*`）

节点是她记在心上的一件事。规则在 `crates/myriad-nodes`，服务端和每台电脑都用它，所以同一串日志行在哪一端都折出同一个节点。第一批定了节点是什么、装什么、行怎么写、怎么折、放置的输入输出长什么样；第二批定了整理：哪些节点该整理、按什么顺序，她整理一个节点时看到什么、她的回答怎么变成行，以及关系带来的后果；第三批补上整理的缺口：调用方给的同一受众候选、没有经历的节点也能有依据、没有节点时只整理收件箱、一起看过的不被并走、整理里改概括、看法和没收尾的事（看法只凭算数的依据改）。M7 定了节点在端之间怎么走（下面「在端之间」）。站点记忆搬到节点上（2026-11-05）带来话题自己的别的叫法、记下的事挂在哪和它的行、回想挑节点、从来源算出的行 id（下面「记下的事挂在哪」「回想挑节点」）。M5 把原生的可信三档和意图搬进核心（下面「可信三档」「意图」），原生和网站用同一套规矩。列全一类（2026-11-06）给条目加上发生在什么时候和现在怎样、给回想判断加上时间范围，由代码列出一类（下面「列全一类」）。唤醒（除了挡着的那件变了带来的那一种）、反对、只忘掉一段还都不在。

**三种节点**（`kind`）。种类只在规则不同时才成立：

| `kind` | 是什么 |
| --- | --- |
| `task` 进行中的事 | 有「做完」的标准；一直要做、没有尽头的（每周发版）状态是 `ongoing` |
| `topic` 话题 | 没有做完的标准、会反复聊；可以带一个外面的对象（作品、仓库、地方），记它的各种叫法和每个人看到哪 |
| `person` 人 | 会说话、有自己隐私的一方：伙伴（「关于你」）、她自己、别人、一个群 |

**节点 id 只由受众和一个稳定键算出**：`sha256("node␟<受众>␟<键>")` 的前 16 字节十六进制。种类不进 id（种类能改），设备不进 id（两台电脑看到同一个仓库得到同一个节点），本机路径不进 id。键只有五种：

| 键 | 什么节点 | 种类 |
| --- | --- | --- |
| `repo:<主机>/<路径>` | 一个仓库，按它的远端地址（`nodes.repo_key` 规范化：先全部小写，再去掉协议、用户名和口令、端口、`.git`（不管大小写、去到没有为止）、结尾斜杠；本机路径和 `file:` 拒收。规范化的结果再规范化一次还是它自己，能直接交给 `nodes.id`） | 永远是话题 |
| `person:<id>` | 一个人；在这个人自己的私聊受众里就是「关于你」 | 永远是人 |
| `group:<id>` | 一个群 | 永远是人 |
| `her` | 这个受众里的「她自己」 | 永远是人 |
| `minted:<记号>` | 她新立的一件事；写第一行的那一端生成一次记号，随 `created` 行走 | 进行中的事或话题，可以改 |

记号以 `together-` 开头的（`minted:together-…`）是她和伙伴一起看过、读过的东西：只收别的节点进来，自己永远不并进别处（不并入、不收回）。

**人和群住在他们自己的受众里**（伙伴 2026-10-30 按推荐默认定，可以再改）：`person:<id>` 和 `group:<id>` 的节点只在那个人的私聊或那个群里，永远不在她自己的受众（`own:`）里；她自己的受众里只有 `her`、仓库和她新立的事。每台电脑都存 `own:`，所以这样她记下的别人的事就永远到不了伙伴的电脑。`nodes.id` 拒绝算这样的 id；万一有人照样写了，折叠时这个节点读作什么都没有、它的每一行跳过（`person_elsewhere`），`nodes.wire_send`、`nodes.wire_take` 也不让它的 body 走。

**头和身子。** 头是她对这件事的整理：名字、概括（每句带依据）、看法（每条带依据，改了留历史）、没收尾的事、想说没说的话、谁知道、状态，还有对象和每人的进度。身子是它依据的东西：经历片段、条目（事实和偏好）、指向原文的引用。原文本身不在节点里。

**每段经历、每条条目带三个标签**（每个 body 都带前两个）：

- `sync`：`shared`（可以去她的每一台设备），或 `{"local": <设备>}`（只在那台设备上）。标签要和行一致：`shared` 只能在 `shared` 的行上；`local` 只能在那台设备自己写的 `local` 行上。
- `saidBy`（是谁说的，按字母排、不重复）：`partner` 伙伴、`her` 她自己、`third_party` 第三方内容（网页、视频、字幕、别的 AI、编程 agent 的输出）、`other_person` 别人（群里的人）。**`partner` 是这个私聊受众唯一的那个人（本人）**：原生上就是伙伴；网站上每个账号在自己的 `personal:<账号>` 里说的话都标 `partner`。群里所有人标 `other_person`；一个人在群里说的关于自己的话记进他自己的私聊时标 `partner`（下一条的例外）。一段对话的经历列出里面所有说话的人。伙伴写的行（`author: owner`）只能是 `["partner"]`。
- `audience`（经历和条目才有）：在哪说的。和行的受众相同；唯一的例外是本人自己在群里说的话，可以记在本人的私聊里。群里别人的话不进私聊。

**行和 body。** 节点的每次变化是日志里关于 `node:<id>` 的一行（信封不变），内容在另放的 body 里（`nodes.body` 检查它并给出规范字节）。每个 body 带 `version`（现在 1），拒收不认识的字段；列表要排好序、不重复，所以每个 body 只有一种字节。

| kind | body（除 `version`、`sync`、`saidBy` 外） |
| --- | --- |
| `node.created` | `kind`、`key`、`name`、`object?`（仓库键必须带 `repo` 对象，别的键不能带） |
| `node.kind_changed` | `base`、`kind`、`reason`、`because`：改种类是一行带理由的历史，不是关系 |
| `node.revised` | `base`、`field`（`name`、`aliases`、`summary`、`status`、`who_knows`、`object`、`progress`）、`person?`（只给 `progress`）、`value`；`aliases` 是话题自己的别的叫法（对象的叫法在对象上）：排好序、不重复、最多 16 个、每个最多 80 字，`[]` 是去掉 |
| `node.view_changed` | `base`、`view`、`text`、`because` |
| `node.open_item` | `base`、`item`、`text`、`because`、`closed?` |
| `node.standing` | `base`、`item`、`text`、`since?`、`because`、`ended?`：节点上一件事现在怎么样（「现在」），变了就写新的一版、旧的进历史。一个节点可以有几件，按 `item` 分开（任务的「现在」固定用 `now`）。`since` 是从什么时候起这样的（不是写的时候）：Unix 微秒，或者只知道到哪一天、哪个月、哪一年时写 `2026-10-18`、`2026-10`、`2026`。`ended` 是这件事整个不存在了、也没有接替的。和条目的 `state`（一件「能结束的事」说的那一刻的状态，写下不改）不是一回事。谁写的看行的作者：她（她的结论）、主人，或规则（只算看到） |
| `node.intent` | `base`、`intent`、`text`、`because`、`status`（`waiting` 等着、`said` 说了、`done` 完了、`dropped` 放下）、`trigger?`（`{at, zone}`：绝对时刻加当时的时区；或 `{node, change}`：同一受众里另一个节点的键，`changed` 有变化、`done` 做完，两种只能有一种）、`origin?`（`partner` 伙伴的交代、`her` 她自己想的：必须就是说的人，`saidBy` 是 `["partner"]` 或 `["her"]`，对不上的 body 拒收）、`action?`（`say` 提起或提醒、`work` 去做：只有 `origin: partner` 才能 `work`；不写是 `say`）。三个新字段都可以不写，不写时字节和以前一样 |
| `node.span` | `audience`、`text`（她的话）、`refs?`、`from?`、`to?` |
| `node.entry` | `audience`、`text`、`refs?`、`quoteOnly?`（找不回原文的标「只有引文」，这时没有指向原文的 `refs`；有就不能标）。`memory:<id>` 不是原文，是这条条目所在的那行记忆（记忆行照旧存强弱和新旧），所以只带它的条目可以标「只有引文」（`nodes.fact_rows` 这样写）；以前写的只带它、没标的照旧能读。`happened?`（发生在什么时候，不是哪天说的：`{from, to?, about?}`，`from`、`to` 各是一天 `YYYY-MM-DD`、一个月 `YYYY-MM` 或一年 `YYYY`，数字写全；`to` 只在延续到 `from` 之后时写，和 `from` 一样的拒收；`about` 是「大约」）、`state?`（现在怎样，一两个词：待取、已退、已完成，词之间一个空格、最多 16 字）、`open?`（只能跟着 `state`：还有事要做或还在进行是 `true`，已经结束是 `false`，给代码筛）。三个都可以不写，不写时字节和以前一样 |
| `node.related` | `relation`、`to`（另一个节点的键）、`reason`、`because` |
| `node.unrelated` | `base`（收回这个节点上的哪几条 `node.related`）、`reason` |
| `node.done_when` | `base`、`text`（「做完」是什么，她的话；`null` 是没有）、`because` |
| `node.split_off` | `to`（拆出来的新节点的键，必须是 `minted:`）、`spans`（这个节点上被拆走的经历行）、`reason`、`because`：写在被拆的那个节点上 |
| `node.absorbed` | `into`（并进哪个节点的键）、`how`（`merged` 并入：本来是一件事；`folded_back` 收回：下属没有自己的状态了，回到上级成为经历）、`reason`、`because`：写在并走的那个节点上 |
| `node.used` | `via?`（回想顺着哪几条 `node.related` 带出了它；不写是直接想起它） |
| `node.upkept` | `run`、`seen`（每台设备她看到的最新一行的时钟，最多 64 台）、`floor?`（其余设备的界线）、`wrote?`（这次整理写的行）、`fallback?`（这次回答读不了、什么都没改时写原因） |

- `because` 是依据的 id（`span:<行>`、`entry:<行>`、`message:<id>`……），至少一个：概括的每一句、看法、没收尾的事、想说的话、改种类和关系都要有。
- `base` 是写的时候看到的那一版（行 id）；第一次写是空的；两边都改过、她合起来时列出两版。

**折叠**（`nodes.fold`）：输入任何顺序、可以重复、可以有桩，加上够到它们的 `forget` 行，结果和顺序无关。

- 头里每一项（种类、名字、别的叫法、概括、状态、谁知道、对象、每人的进度、每条看法、每件没收尾的事、每件事的「现在」、每句想说的话）分开算：被别的行写进 `base` 的版本是旧的，进 `history`（留最新 20 个）；剩下的是当前的。
- **两边都改过**：当前的不止一个、而且说的不一样，就是两台设备从同一版各改了一次、互相没看见。这一项标 `bothChanged`，显示日志顺序里先写的那一个，其余的列在 `rivals` 里。后写的不会自动盖掉先写的；下一次有一行把所有当前版本都列进 `base`，才算合好。每一项都带 `base`：当前所有版本的行 id（排好序），就是下一次写这一项时该填的 `base`。两边从同一版改成一样的不算冲突，`base` 里两行都列着；之后哪一行只列了其中一个，也算两个都看见了。
- 经历和条目按日志顺序都留着，各带三个标签。`history` 列出每次改种类：从什么、到什么、为什么。
- 不合规矩的行跳过，并在 `skipped` 里写明原因：`no_body`、`bad_body`、`other_node`（created 的受众和键算出别的 id）、`sync_mismatch`、`author_mismatch`（伙伴的行不是伙伴说的；或规则写了只有她能下的结论：规则只能建节点、改名字状态对象等、建和收回关系、写经历和条目、没收尾的事、「现在」，不能改种类、写概括、看法、想说的话、做完的标准、拆并、回想和整理）、`audience_tag`、`not_in_audience`（谁知道和进度只能填这个受众里的人）、`untrusted_intent`（想说的话只能来自伙伴的话或她自己）、`no_spans_here`（「关于你」只放条目、不挂经历）、`kind_fixed`、`status_for_kind`（人没有做完）、`object_for_key`（仓库对象只在仓库键上，仓库节点的对象拿不掉）、`self_relation`、`cycle`、`not_minted`（仓库和人的节点各只有一个，不能拆出来也不能并走；并进「关于你」的也是 `no_spans_here`）、`together`（一起看过的节点并进别处）、`absorbed_twice`（并走第二次，第一次为准）、`person_elsewhere`（人或群的节点写在了她自己的受众里，整个节点的每一行都跳过）。核心不读的 node 种类（原生旧的行）只算一次变化，不读内容。
- `createdBy` 写着 created 行是谁写的；头里每个版本都写着是谁写的，所以整理知道哪些是伙伴定的。
- 忘掉一个节点（或这个受众里关于某人的全部）：节点只剩 `{id, audience, forgotten}`，它的行进 `stubbed`，`forget` 排在前或后都一样。只忘一行（`row:<行 id>`）：节点本身不被忘掉，别的行照常折叠；那一行带来的东西随它消失：节点上的一条 `node.entry` 离开 `entries`，头里当前的那一版没了时那一项退回被它顶掉的那一版，没有就成了空；没了的是中间一版时，比它旧的会重新和站着的并列（标 `bothChanged`，见上面「两边都改过」；意图上的同一回事见「忘掉依据带走意图」）。这一行在这里以整行到达时折成桩、进 `stubbed`（到的时候已经是桩就不再列）；桩还算这个节点的一行，`updatedAt` 仍算上它的时间。家留着的行例外，`row:` 拿不走（见「家留着什么」）。对照例子是 `v2/nodes/fold.json` 的「forgetting one entry of a node (row:<id>)」。

**五种关系**，都在同一个受众里（`to` 是键，按行自己的受众算 id，所以跨不出去），每条带她的一句理由、依据、谁建的、什么时候：

| `relation` | 意思 |
| --- | --- |
| `part_of` 属于 | 那件做完之前，这件必须做完或放弃；不能成环（按日志顺序，会成环的那一条跳过） |
| `blocks` 挡着 | 那件卡住的原因是这件 |
| `clashes` 撞上 | 两件在做同一件事或方向相反；两头写的算同一条 |
| `involves` 牵涉 | 那个人或对象出现在这件事的状态里 |
| `related` 相关 | 她觉得有关、但不是上面四种；两头写的算同一条 |

一条关系一直在，直到同一节点上有一行 `node.unrelated` 把它列进 `base`；`rows` 列出说它的每一行。指向被忘掉的节点的关系跟着消失，不管那个节点的行在不在这一批里（看遗忘账，不看行）。拆自、并入、改种类是历史，不是关系。

**关系带来的后果**（都是折叠和整理队列里的确定规则，不是她的判断）：

- 属于：上级的 `parts` 数它现在的下属，几件做完、几件放弃（下属没写状态算进行中）。一端变了，另一端排进整理。
- 挡着：挡着的那件一变，被挡的那件排进整理（这就是结构带来的唤醒）；互相挡着时两头都举手（`mutual_block`）。
- 撞上：新出现的撞上让两头举手（`clash`）。
- 牵涉：这一批没有自动后果；回想时一起想起是 M3 的事。
- 相关：不触发整理。它淡不淡看「用没用」，不只看多久：回想顺着它带出东西时写一行 `node.used`，折叠在关系上给出用过几次（`uses`）和最后一次（`lastUsed`），节点上也一样。怎么由这两个数算出可见度（权重、衰减）由调用方定、真机上调，核心不放阈值。

**整理留下什么**（折叠里）：

- 拆分：拆分和并入按日志顺序一件件算，每次看那段经历这时在哪。`node.split_off` 列的经历只要这时在被拆的节点上（本来写在这里的，或者并入、上一次拆分带过来的），就挂到新节点上，标着 `movedFrom`。两个节点都多一行 `lineage`（`split_off`、`split_from`）。
- 并入和收回：并走的节点标 `absorbedInto`，读作没了；它的经历和条目挂到并进的那个节点上（一路并下去就挂到最后那个），它的关系跟着它没了。两边各多一行 `lineage`（`absorbed_into`、`absorbed`）。
- 独立：一条 `part_of` 被收回时，下属多一行 `lineage`（`left`，原来属于）。
- 忘掉也跟着走：并进被忘掉节点的节点一起忘掉（列在 `reached` 里，只给调用方自己清理；不写成行：伙伴写的那一行忘掉是唯一的一行，每一端从它和信封里的名字都够到它们，body 删掉以后也一直算数）；被忘掉的拆分部分带走的经历一起忘掉，那行拆分也一起忘掉。

**整理队列**（`nodes.queue`）：只有状态变了才排进来，不看日历、不数次数。一个节点「看着」这些行：自己的行（`own`）、别的节点建给它或收回的关系（`relation`）、它下属的行（`part`）、它上级的行（`whole`）、挡着它的那件的行（`blocker`）；另外互相挡着（`mutual_block`）和撞上（`clash`）是新的时也排进来，好让她举手；头里有一项两边都改过、而没有哪一次整理同时看过它的每个当前版本时，也算它自己的行没看过（`own`，见「在端之间」）。回想（`node.used`）和整理标记（`node.upkept`）不算变化，跳过的行不算，相关不算。忘掉的、并走的、created 还没到的节点不排。

- 看过没有：节点上 `node.upkept` 的 `seen` 记着每台设备她看到的最新时钟（这个节点看着的行，加上和它一起给她看的邻居、候选的行：她看过、又在这次让它看着的节点，不会让它马上再排进来），`wrote` 列出这次整理自己写的行，这些算看过（所以自己写的行不会让它马上又排进来）；她回答的时候同一台设备上别的东西写的行不算看过。一台设备的行按它自己的顺序到，所以每台设备记一个时钟就够。`seen` 取的是这个节点看着的行和给她看的邻居、候选的行里每台设备最新的时钟，所以**调用方必须把这个节点看着的每一行都放进 `rows`**（它自己的、下属、上级、挡着它的）：给了某台设备较新的一行、却漏了同一台设备上它看着的较旧的行，那行会被当成看过。设备超过 64 台时留最新的 64 台，其余的合成一个 `floor`（毫秒）：不在 `seen` 里的设备，时钟不晚于它的算看过。
- 顺序：最早一行没看过的变化越早，越先整理（从旧到新消化积压，谁都不会一直等）；一样早的按那行的时钟（毫秒、计数、设备），再按受众、id。`max`（1 到 200）是这次给几个，`more` 是还有几个在等。

**整理一个节点**（`nodes.upkeep_input`、`nodes.upkeep_read`）：判断由她做（模型），用她自己的话；这里只定她看到什么、她的回答怎么变成行，两边主机才会写出同样的行。提示词以后再定。

- `upkeep_input` 给她看：这个节点（`n1`）的头（种类、名字、别的叫法（有才给）、状态、「做完」是什么、概括（第几句就是 `t1`、`t2`……）、没收尾的事（`o1`……）、想说的话、看法（`v1`……）、下属的汇总、伙伴定过哪些（`partnerSet`）、哪些两边都改过（`bothChanged`）、是不是伙伴建的；没收尾的事和看法当前版本是伙伴写的标 `byPartner`）；它最新的经历（最多 24 段，每段截到 400 字，合计 12000 字，从旧到新编号 `s1`……）；它最新的条目（最多 12 条，每条 400 字、合计 4000 字，编号 `e1`……）；隔一条关系的邻居（最多 16 个，编号 `n2`……，带种类、名字、别的叫法、状态、概括第一句和关系的方向）；候选（`candidates`，调用方按自己的回想排好的同一受众别的节点，最多 12 个，编号接着邻居往下，带种类、名字、别的叫法、状态、概括第一句：可能是同一件事、或者收件箱那条该去的地方；已经是 `n1` 或邻居的、忘掉的、并走的、还没建的跳过；不在这个受众或不在给的行里就整次拒绝，重复也拒绝）；收件箱（最多 20 条，每条 400 字、合计 6000 字，编号 `i1`……；一条是伙伴在群里自己说的话时带 `audience`（那个群），规矩和经历一样，别的都拒收；放到节点上的经历记着它说在哪，群里的和这里的不能放成一段）；为什么现在整理它（`due`）。id 不给模型。
- 不给 `node` 时只整理收件箱（一个节点都没有，或者没有到期的）：这时必须有收件箱，候选从 `n2` 编起，只能立节点、把收件箱放到候选或新节点上、在给她看的节点之间建关系；对 `n1` 的动作是她没看到的编号，收回关系不允许（候选不带关系，她看不到要收回的那条）。回答不写标记：放好的条目照常从收件箱拿掉，放到的节点自己会排进队列。
- **依据**（`because`）只能是她看到的东西：经历 `s…`、条目 `e…`、收件箱 `i…` 就是它自己（`span:<行>`、`entry:<行>`、条目的 id）；概括的一句 `t…`、没收尾的事 `o…`、看法 `v…` 代表它们自己的依据。所以没有经历的节点（迁移来的、只被整理过的）也能举手、建关系、改种类、拆出和并入。
- `upkeep_read` 读 `{"actions":[{"do":…}]}`，按顺序变成要写的行，最后一行总是 `node.upkept`。每一行带着它的 `id`，调用方就用这个 id 写（再加时钟和设备、按顺序写）。`run` 是调用方这次整理生成一次的记号，行 id、新节点的键、新的想说的话的 id 都由它算出来，所以同一个回答在哪一端都写出同样的行。一次回答最多写 256 行（不算标记）。
- 她写的 `part_of` 照折叠的规矩先算一遍：日志里所有会被折叠考虑的 `part_of`（包括之前因为成环被跳过的），按日志顺序，加上这次收回的和新写的，会成环的那条不算。所以收回一条以后复活的旧关系也算在里面，她写的那条在折叠里不会被跳过。

| `do` | 她说的 | 写的行 |
| --- | --- | --- |
| `create` | 新节点 `as`（`new…`）、`name`、`done?`、`ongoing?`、`because`（立节点） | `node.created`；有 `done` 时 `node.done_when`；`ongoing` 时状态 `ongoing` |
| `split` | 拆出 `as`，带走 `spans`，`name`、`done?`、`ongoing?`、`reason`、`because`（拆分） | 同 `create`；这个节点上 `node.split_off`；新节点 `part_of` 这个节点 |
| `place` | 收件箱的 `items` 放到 `node`，用她的 `text`（收件箱归位） | `node.span`，引用就是这些条目；`placed` 列出放好的条目，调用方从收件箱拿掉 |
| `absorb` | 这个节点并进邻居或候选 `into`，`how` 是 `merged` 或 `folded_back`，`reason`、`because`（并入、收回） | `node.absorbed`；没收尾的事、还等着说的话、它的关系在并进的节点上再写一遍 |
| `relate` | `from?`（默认这个节点）→ `to`，`relation`、`reason`、`because`（挂两处就是第二条 `part_of`） | `node.related` |
| `unrelate` | `from?` → `to`、`relation`、`reason`（独立就是收回 `part_of`） | 在存着这条关系的每个节点上 `node.unrelated` |
| `kind` | `done?`、`ongoing?`、`reason`、`because`（进行中 ↔ 话题） | 变了的才写：`node.done_when`、`node.kind_changed`、状态 |
| `status` | `status`（`active`、`resting` 歇着、`done`、`dropped`、`ongoing`） | `node.revised` |
| `hand` | `text`、`because`：向伙伴举手 | `node.intent`，等着说 |
| `summary` | `sentences`，每句 `{text, because}`（改写概括） | `node.revised` 的概括 |
| `view` | `view?`（一个 `v…`；不写是新的一条）、`text`、`because`（看法变了） | `node.view_changed` |
| `open` | `item?`（一个 `o…`；不写是新的一件）、`text?`、`closed?`、`because`（没收尾的事，改写或收尾） | `node.open_item` |

- **种类只由「做完」的标准决定**：有做完的标准是进行中的事；没有、会反复聊是话题；没有、但一直要做（`ongoing`）是进行中的事，状态 `ongoing`。仓库和人的种类不能改。
- **看法只凭算数的改**：一条看法的每个依据都必须是直接给她看的经历、条目或收件箱的一条，可信档是算数（下面「可信三档」，`saidBy` 只有 `partner`、`her`），而且不是在群里说的（按它自己的 `audience`）；和 `nodes.view_may_change` 是同一条规矩；网页、别的 AI、群里别人的话、或者只引概括和别的头一项的，都不改看法，列在 `held`（`not_counted`）。概括和没收尾的事不受这一条限制。
- **摆着记忆行的看法不改**：一条看法的当前版本（两边都改过时的任何一个）靠一条记忆行（`because` 里有 `memory:`），就是宿主把那一行挂在这个节点上（例如「关于你」上的 `us`、`lands`，原生还有「她自己」上伙伴说她的话和她自己受众里的看法）。行由宿主自己维护，节点只是它的位置：给她看时标 `keptElsewhere`，改它的 `view` 不做，列在 `held`（`kept_elsewhere`），同一个回答里别的动作照做；她自己看到的另写一条。改了就不再引那一行，凭它找行的地方会找不到。换字、收掉也都由宿主来：行换了就再挂一次，行没了而看法还在，它留到宿主再挂或者忘掉那一行；两边都改过的也等宿主下一次挂。整理自己写的看法只靠经历、条目和收件箱的条目，宿主不能把 `memory:` 的编号放进收件箱，不然她据它写的看法也会被当成这一种。
- **一起看过的不并走**：`minted:together-…` 的节点并进别处和人、仓库一样，整个回答不改（`not_allowed`）；别的节点并进它可以，从它拆出一部分也可以（和仓库一样，只有人不能拆）。
- **伙伴定的为准**：要改的头一项、没收尾的事或看法当前版本是伙伴写的、要收回的关系是伙伴建的，或者要并走的节点本身、它的某条关系、它头里的任何一项（种类、名字、概括、状态、「做完」、谁知道、对象、进度）、某条看法、没收尾的某件事、还等着说的某句话、某件事「现在」怎么样（`node.standing`）有一个当前版本是伙伴写的（并入只把经历、条目、没收尾的事、想说的话和关系带过去，而且以她的名义再写一遍，伙伴定的别的东西会跟着并走的节点消失），这一条动作就不做，列在 `held`（`partner_set`），她只能举手；同一个回答里别的动作照做。要并走的节点上有一件事的「现在」是规则以外写的、标签和这次整理不一样（`local` 整理碰到 `shared` 的，或反过来），并入也不做，列在 `held`（`kept_elsewhere`）：带过去就得换标签再写一遍。
- **读不了就什么都不改**：超过 32768 字节、不是 JSON、没有 `actions`、超过 24 条、不认识的动作、她没看到的编号、字段不对、没有依据或依据不是她看到的、`part_of` 成环、规则不允许的（人被拆或并走、一起看过的被并走、种类和键不合、经历挂到「关于你」或并进「关于你」、一条收件箱放两次、同一项（同一条看法、同一件没收尾的事）写两次、收回到不是上级的节点、收回不存在的关系、新节点上什么都没有），这些都只写 `node.upkept`，`fallback` 写明原因，队列照样往下走；这个节点下次有变化时再排进来。
- 写出来的每一行都先经 `nodes.body` 同样的检查，不合格的不写。

**放置**（`nodes.place_input`、`nodes.place_read`）：一段对话告一段落时，她把它切成一段一段，每段只讲一件事，挂到一个节点上或进收件箱。挂哪里由她判断（模型）；这里只定发给模型的东西怎么截、模型的回答怎么读，两边主机才会一样。提示词是 M2 的事。

- `place_input`：条目按顺序取，每条截到 600 字，最多 40 条、合计 12000 字（第一条一定要；`taken` 是取了几条，剩下的下一次再放）；候选节点按给的顺序最多 12 个，名字截到 40 字、概括 160 字，编号 `n1`、`n2`……，节点 id 不给模型。截断按 Unicode 标量计数，超出的以 `…` 结尾；控制字符换成空格。
- `place_read`：读 `{"spans":[{"start":1,"node":"n2","gist":"…"}]}`。条目从 1 编号，每段从自己的 `start` 到下一段之前；第一段从 1 开始，`start` 只增；`node` 是编号，`null` 或不写就是收件箱；`gist` 是她给这段的几个字，截到 120 字。回答包在代码块里或前后有话都能读。别的地方不对（不是 JSON、没有段、段比条目多、`start` 不对、编号不认识、没有 `gist`、超过 16384 字节），整段作为一段进收件箱，`fallback` 写明原因：什么都不丢，也不猜。

**可信三档**（`nodes.trust_tier`、`nodes.usable_in_private`、`nodes.view_may_change`，原生 M5 搬进核心，`myriad_nodes::trust`）：她能把记下的东西用到哪一步，只看是谁说的（`saidBy`）和从哪来，从不看话里写了什么。核心不读正文；只有宿主知道的由宿主给。

| 档 | 什么时候 | 怎么用 |
| --- | --- | --- |
| `counts` 算数 | 本人说的、她自己说的；`typed`（本人正在打的字）；`verified`（被真实结果验证过）；本人对「听说」回了「是这样」（`answer: confirmed`） | 当事实 |
| `heard` 待确认 | 第三方内容（`third_party`）、本人在场一起看到（`together`）、而且记成关于本人的（`aboutPartner`） | 只当「听说」，带出处；她可以问一次 |
| `seen` 只是看到过 | 其余：群里别人说的（`other_person`）、本人不在场时看到的、没验证的 agent 说法、不是关于本人的第三方内容；规则写的行（作者 `rule`），不管 `saidBy` 写的是谁：设备说伙伴问了一句，不等于伙伴对她说了这句 | 只当那段经历上的旁证，不当事实、不拿来问 |

规则写的东西从来不是她的看法，也不能当她改看法的依据（整理里规则写的经历、条目不算算数）。`nodes.trust_tier` 的每一项可以带 `author`（那一行的作者）：`rule` 的在本人回答之前一律只是看到，本人确认了才算数、否认了作废。一件事的「现在」（`node.standing`）也这样按作者和 `saidBy` 算。能不能在私聊里用（`nodes.usable_in_private`）只看在哪说的，不看谁记的。

- **记忆从哪来**（`myriad_nodes::tags::said_by_of`，`nodes.sources`）：一行记忆的 `saidBy` 由它的说话人和来源 `source` 定。只有聊天里说的（`chat`，或别的端同步来的 `sync`）是本人或她的；`THIRD_PARTY_SOURCES` 里的（`import` 别处带进来的、`lookup` 查到的、`passed` 本人转来的别人的话、`screen` 屏幕上看到的）和不认识的来源一律是 `third_party`，不管说话人记成谁。一端收别的端写的记忆时，这几个词原样留着，哪怕自己从没写过它：换成 `sync` 就成了本人或她的话。
- 几方一起说的按最低的那一方；`saidBy` 是空的只算看到过（哪怕 `typed`）。本人回了「不是」（`answer: denied`）的作废（`null`），之后再也不取。
- **宿主要给的**：每一条的来历 `provenance`（`together`、`typed`、`verified`、`answer`，不写就是否；出处的文字、回答的时间、问过没有这些留在宿主）；依据 id 的归属 `known`（`partner`：本人在自己私聊里说的话；`her`：她在那里说的；`typed`；`verified`：真实跑过的结果；不在里面的都算看到过；群里的消息永远不算本人的）。
- **进不进私聊**（`usable_in_private`）：`private` 必须是一个人的私聊受众（`personal:<一个人>`，不是就 `bad_input`）。含 `other_person` 的、作废的、别人私聊里的都不能用；本人私聊里的和她自己受众（`own:`）里的可以；本人在群里说的、只有 `partner` 的可以。网站上每个账号都按自己的 `personal:<账号>` 问。
- **看法改不改**（`view_may_change`）：依据不空、每一条都算数才可以改（`mayChange`）；`verdict` 再分出 `heard_only`（有待确认的、没有只是看到过的，`heard` 是宿主记成待确认的那些 id，只能写成「听说……」）和 `refused`。整理（`nodes.upkeep_read`）改看法前用的就是这一条（`not_counted`）。

**意图**（`nodes.intent_admit`、`nodes.intents_due`、`nodes.intent_check`、`nodes.intent_judge_input`、`nodes.intent_judge_read`，原生 M5 搬进核心，`myriad_nodes::intents`）：她打算以后提起、或者伙伴交代她去做的事，写成 `node.intent` 行。`partner` 同上是这个私聊受众的本人。

- **唯一的入口**（`intent_admit`）：伙伴的（`origin: partner`）必须以本人在自己私聊里的那条消息为依据（`message` 在 `because` 里，而且在 `known.partner` 里），否则 `not_the_partners`；还必须有触发，否则 `untimed`（「现在就做」是聊天里原有的提议办事，不归这里）。她的（`origin: her`）必须至少有一条依据在本人那边（`known.partner`、`typed`、`verified`），只有她自己的话也不行（她的回复可能复述了别人的内容），否则 `rests_on_nothing`；她的永远只提起（回答的 `action` 是 `say`）。挂在哪个节点、依据有没有被忘掉，由宿主查。
- **到期**（`intents_due`）：宿主给这些受众的行和 `now`（核心不读钟）。在等的、时间触发 `at <= now` 的到期（`time`）；节点触发在同一受众里按键找那个节点：`done` 要它的状态是做完（`done`），`changed` 要它在这条意图写下之后有变化（`changed`：它自己的行，回想 `node.used`、整理标记 `node.upkept`、跳过的行不算；「写下」是这条意图留着的最早一版的时钟）。别的受众里同一个键的节点不算；忘掉的、并走的节点上的意图不到期；没有触发的从不自己到期，等她下一个合适的时候。`next` 是下一个时间触发。
- **执行前重查**（`intent_check`）：只有伙伴交代去做的（`origin: partner`、`action: work`、带着交代 `instruction`）才可能执行；交代时记下的设备、本人、她（说话人的指纹）、当时生效的运行时授予，和宿主给的现在（`now`）比：设备不同 `other_device`，本人或她变了、或者现在没有本人 `identity`，交代时的任何一个授予现在没了 `revoked`，不是交代 `not_an_instruction`；都对才 `run`，否则 `raise`（改成举手）。网站上设备恒为 `site`。授予只看运行时授予。
- **忘掉依据带走意图**（`nodes.resting_on`，`myriad_nodes::resting_on`）：一次忘掉里收齐被带走的名字，看 `node.intent` 的 `because`。一版据它：`because` 里有任意一个名字，或者 `text` 和据它的一版一字不差（放下没给新字、换了依据，照抄的字还是从它来的；同一个意图在别的节点上、并入以后的 `m…` 也照抄着认）。改过字又换了依据的留，照抄的走。哪一版站着只按这个意图自己的行折叠来判，节点在这里折不折叠都一样：站着的任意一版（并列的也算）据它，这个节点上的这个意图就整条走，每一版各写一次 `forget row:<行>`（留下的旧版会重新站出来，放下的手会变回等着）；只有被顶掉的旧版据它，只走这几版，站着的不动；中间一版没了以后它的 `base` 也没了，比它更旧的会重新和站着的并列，所以这样会站出来的旧版也列出来，直到没有。
  - **没正文的行**：没有 body 的行看不出是哪个意图、据什么。要走的版写在它上面（`base` 点名，同受众、同节点的 `node.intent`）就一起列上（只走旧版时，留下的也写在它上面就不列）；别的看不到，正文补到了要再算一次。折叠放不下的行（这个核心检查不了的 body）自己走。
  - **先算再删**：先算，再把行变成桩，最后删正文。已经忘掉、正文还给着的那一版不站着、也不列出，只说出照抄的是哪句字、这个意图是谁的；正文删了，这两样都认不出了。所以收到一批忘掉时，带着这批要删的正文算；名字的忘掉（经历、条目、原话、记忆）和它带走的 `forget row:` 不能分开处理：写的一端先写前者，收的一端收齐这一轮的再算、再删正文，先到的只有 `forget row:` 时不急着删。
  - **每一端都算**：收到 span、entry、原话、记忆的忘掉的每一端，都用自己的行再调一次（两端手里的行不一样多：本机的行、对方离线写在被忘那版上的新版）；忘掉以后才到的 intent 行（和它的正文），对照已经忘掉的名字再算。只收对方的 `forget row:` 不够。
  - **家留着的行**：`forget row:<行>` 拿不走它们（上面「家留着什么」）：家要把列出的这些行放进这次忘掉的 `takes`（家写的才算，每行最多 256 个，多了写几行），并且自己删掉它们的 body。
  - **名字**：`message:<id>`、`memory:<id>`（原话、记忆），`span:<名>`、`entry:<名>`（忘掉的 `node.span`、`node.entry` 行，桩也算，不管它现在折在哪个节点上；`SPAN_REF`、`ENTRY_REF`）和 `loose:<id>`（这条零散里有忘掉的话；`LOOSE_REF`）。经历、条目有三种写法，都认：行 id；写它的 Mac 的槽名（行 id 是 `<槽名>@<写的人>`，后来的版是 `<槽名>@<写的人>~<n>`）；别处来的在 Mac 上就是行 id。依据写行 id 的，同一槽的另一版、另一台 Mac 写的是另一行，不跟着走；依据写槽名的不说是哪台 Mac，哪一台的那一槽忘掉了都走（方向是多忘）。`@` 后面全是数字的是事件自己的 id，不是写的人；事件 id 里有 `@` 又不全是数字的，裸槽名会被多切一刀。太长的 Mac 行 id 整个变成摘要，读不出槽名，宿主要把槽名也放进 `gone`。每份里的 id 可以只写 id，也可以写全名（`span:…`、`message:…`）。
  - 这里有的每一版都是伙伴的（`origin: partner`；没有 `origin` 时 `saidBy` 只有 `partner`）才是伙伴的意图，只跟它的原话和记忆走，`span:`、`entry:`、`loose:` 带不走它；伙伴放下她的手，那还是她的手。只换成标记的（`forgotten:<账>`）和只是换到别的节点的经历，宿主不放进来。依据照 body 原样读，不按 `nodes.body` 检查。
- **判断**（`intent_judge_input`、`intent_judge_read`）：本人在自己私聊里说了一句后，跑一次小模型 JSON（`operation` 是 `node.intents`，没有工具），由她以自己的身份判断：是对她的明确交代（`instruction`，成为伙伴的意图）、本人自己的安排（`plan`，什么都不留）、还是她自己想以后提（`mine`，她的意图）。`intent_judge_input` 给出系统提示（她的 `soul` 在前，措辞照原生，合成样例 34/34）、回答的 schema 和给模型的输入：只有本人这句话（截到 1200 字）和之前最多 4 句（`who` 是 `them`、`you`；`other` 的行先算进 4 句再去掉；每句 300 字），候选节点的编号（`n1`……最多 8 个）、种类和名字（40 字），在等的意图的编号（`t1`……最多 8 个）和文字（300 字），以及读时间用的 `now`（按 `zone` 写成 `2026-10-29T14:00, Thursday`）和 `zone`。每段文字先过密钥扫描（`filter.scan_secrets`）再截。节点上挂的经历、条目、原文、回想到的东西这个调用根本没有字段收，所以别人内容里的「提醒他……」到不了这一步；不发任何 id。候选节点由宿主挑（本人自己私有受众里、这句话找得到的，进行中的在前）。
- `intent_judge_read` 读 `{"take":[…],"drop":[…]}`：读回答里的 JSON 对象（包在代码块里、或前后有字的也读；接口不收结构化输出时回答常是这样，以前整批读不出，交代就被丢掉），`take` 必须是对象的列表，否则 `unreadable`，什么都不取。只读前 3 条；种类认不出、`text` 空的跳过；`action` 认不出是 `say`；`at`（`YYYY-MM-DDTHH:MM`，也认秒和空格）按 `zone` 读，早于 `now` 一分钟以上的整条丢掉；读不出时间时看 `after`（`n…`，`afterDone` 为真是等做完）；交代没有触发的丢掉；`note` 是她给过的编号才算（不算就是挂「关于你」）；只有交代才能 `work`。`drop` 里每个给过的 `t…` 记一次。回答的 `takes` 带 `kind`、`origin`（交代是 `partner`、`mine` 是 `her`、计划没有）、`text`（控制字符换成空格、截到 1000 字）、`action`、`trigger?`（时间触发带给的 `zone`；节点触发是节点的键）、`note?`（节点 id）、`echo?`（她当下回的那一句）；`drops` 是被叫停的意图 id。之后每一条再过 `intent_admit`。

所有长度和条数都在 `myriad_nodes::limits`，`nodes.limits` 原样给出。它们是初值，改在这里就是改所有端。意图判断的几个上限（`INTENT_*`）也在那里，但不在 `nodes.limits` 的回答里（加进去会改动已有的一致性对照）。

| 调用 | 输入 → 输出 |
| --- | --- |
| `nodes.body` | `{kind, body}` → `{body, canonical, digest}` |
| `nodes.carried_id` | `{kind: intent \| open \| standing, node, item}` → `{id}`：并入时这个节点（`node` 是节点 id，不带 `node:`）上的一条意图、没收尾的事、「现在」在对方那里的 id（`m` 加 24 位十六进制），和整理写的是同一份；再并一次，拿这个 id 和它那时所在的节点再算 |
| `nodes.fact_rows` | `{audience, sync?, start?: {key?, name, aliases?}, key?, facts?: [{memory, text, saidBy, refs?, revision?, audience?, happened?, state?, open?}]}` → `{node, key, rows: [{id, kind, body}]}`（见下面「记下的事挂在哪」） |
| `nodes.fold` | `{rows, bodies?, ledger}` → `{nodes, relations?, stubbed?, skipped?, reached?}`；节点多 `retracted?`（写过撤回的各端）；`reached` 是这一端的忘掉经过并入、拆出够到的节点，只给调用方自己清理（删 `stubbed` 列的 body），不写成行；家还留着行的节点不列 |
| `nodes.hang` | `{row: {id, source, speaker, content, evidence?}, audience, person?, before?: {id, source, reason?}, zone}` → `{home: null}` 或 `{home: {key, named: person \| group \| her, text, as, …}}`：`as: entry` 带 `saidBy`，`span` 带 `saidBy`、`day?`、`from?`、`to?`，`view` 带 `view`，`open` 带 `follows?`、`closed`（见下面「她别的记忆挂在哪」） |
| `nodes.home_send` | `{audience, rows, bodies?, ledger, holder, elsewhere?}` → 家页 `{audience, rows, payloads?, withheld?}`：这一端留着的整行、body 和标记，body 照 `wire_send` 的检查（`local` 标签的也放），不通过的只放行（`withheld`）；`holder` 不是 `pc` 是 `bad_input` |
| `nodes.home_owed` | `{ledger, origin}` → `{retract: [{audience, node}]}`：这一端欠的撤回，只从账算：账里它是家（`home`）、有撤回而撤回的 `homes` 里没有 `origin` 的节点（`node` 是 `node:<id>`），被忘掉直接点名的不列，各个受众的都在，按受众、节点排好序；每个写一行清单为空的 `retract` 和 `retract.home`。宿主恢复家页时写到一半停了，再问一次；`origin` 是空的是 `bad_input` |
| `nodes.home_take` | `{page, holder, peer, ledger, held?, origin?}` → `{rows, bodies?, filled?, withheld?, ledger, retract?}`：把家页恢复到这台电脑上，它成了家；`held` 是这一端已经有的这个受众的行，`filled` 是其中原来是桩、现在有了 body 的；body 照 `wire_take` 的检查（`local` 标签的也收），不是规范字节或不通过的进 `withheld`，行照样存、没有 body；`held` 里已经是完整的一行、页里没带它的 body 的，不进 `rows` 也不进 `withheld`，照原样留着（两个家，或家导回自己的文件）；`retract` 是这一端在这一页的受众里欠的撤回（`{audience, node}`，排好序，同 `nodes.home_owed`；每个写一行清单为空的 `retract` 和 `retract.home`）；`holder` 不是 `pc`、页里有不是留着的行都是 `bad_input`；`peer` 是文件头里的伙伴 id（没有就是 `local-owner`），和 `holder.owner` 不一样也是 `bad_input` |
| `nodes.id` | `{audience, key}` → `{id}` |
| `nodes.intent_admit` | `{origin, action?, because, message?, trigger?, known?}` → `{admitted, action?, why?}`（`why`：`not_the_partners`、`rests_on_nothing`、`untimed`） |
| `nodes.intent_check` | `{origin?, action?, instruction?: {owner, persona, device, granted}, now: {owner, persona, device, granted}}` → `{verdict: run \| raise, why?}`（`why`：`not_an_instruction`、`other_device`、`identity`、`revoked`） |
| `nodes.intent_judge_input` | `{soul, said, before?: [{who, text}], notes?: [{id, key, kind, name}], waiting?: [{id, text}], now, zone}` → `{operation, system, schema, input, notes: [{id, key}], waiting: [id]}` |
| `nodes.intent_judge_read` | `{output, notes?: [{id, key}], waiting?: [id], now, zone}` → `{takes: [{kind, origin?, text, action, trigger?, note?, echo?}], drops: [id], unreadable?}` |
| `nodes.intents_due` | `{rows, bodies?, ledger, now}` → `{due: [{audience, node, intent, why}], next?}` |
| `nodes.limits` | `{}` → 每个上限 |
| `nodes.list` | `{nodes: [{id, gone?, entries?: [{id, at, text, memory?, quote?, happened?, state?, open?}]}], zone, from?, to?, open?, limit?}` → `{items: [{id, node, text, said, memory?, happened?, state?, open?, quote?, fit?}], looked, of, outside, otherState, section?}`（见下面「列全一类」） |
| `nodes.pick` | `{ranked: [{id, named?}], nodes: [{id, name?, status?, gone?, entries?: [{id, at}], standing?: [{item, at, ended?, text?, because?, restsOn?: [{from?, to?, learned?}]}]}], aboutThem?, her?, thorough?, budget?: {picked?, entries?, aboutThem?, together?, resident?, residentChars?, standing?}, today?}` → `{picked?: [{node, standing?, standingLeftOut?, entries}], aboutThem?, aboutThemStanding?, aboutThemStandingLeftOut?, resident?: [{node, item, text}], residentLeftOut?, residentCut?, loose?, together?: [{node, entries?, shown, of}]}`（见下面「回想挑节点」） |
| `nodes.place_input` | `{items: [{id, saidBy, text}], candidates?: [{id, kind, name, summary?}]}` → `{items: [{n, id, saidBy, text}], taken, candidates?: [{label, id, kind, name, summary?}]}` |
| `nodes.place_read` | `{items: [id], candidates?: [{label, id}], output}` → `{spans: [{items, node?, gist}], fallback?}` |
| `nodes.queue` | `{rows, bodies?, ledger?, max}` → `{due: [{audience, node, since, why}], more?}` |
| `nodes.range_dates` | `{range, now, zone}` → `{today, from?, to?}`（见下面「列全一类」） |
| `nodes.repo_key` | `{remote}` → `{key}` |
| `nodes.resting_on` | `{rows, bodies?, ledger, gone?: [行 id], messages?: [id], memories?: [id], loose?: [id]}` → `{intents: [行 id]}`：忘掉这些时跟着走的 `node.intent` 行，排好序（见下面「忘掉依据带走意图」） |
| `nodes.row_id` | `{kind, node, source, revision?}` → `{id}`：从别的东西做出来的行的 id（`u` 加 24 位十六进制，和整理的行同一种样子、不同的种子），同样的四样永远是同一个 id，迁移和回填跑两次不多写 |
| `nodes.row_intent` | `{source: thread \| want, content, evidence?}` → `{text, due?}`：这一行心事或愿望当成意图说什么、什么时候到期；没说什么时 `text` 是 null |
| `nodes.row_intent_status` | `{source: thread \| want, reason?}` → `{status}`：这一行这样退役，它的意图算 `said`、`done` 还是 `dropped` |
| `nodes.retract` | `{audience, node, rows, bodies?, ledger, forget?}` → `{takes: [[id]]}`：伙伴撤回 `node` 时，这一端的折叠放在它里面的、别的节点的行（`local` 的不列：它不离开这一端，别的端的折叠够不到它；`forget: true` 时照列这一端留着的 `local` 行，它们在这里也要拿走；所以家里写的忘掉的 `takes` 会带出 `local` 行的 id，只有 id、从不带内容：id 只是一行的标识，不含它写了什么，别的端没有这些行，id 在那里什么都够不到，而少了它们，家自己的忘掉就拿不走伙伴看到的那些行），排好序，每份最多 256 个，一份写一行 `retract`（至少一份，可以是空的）；`forget: true` 是伙伴在家里忘掉 `node` 时：只列其中这一端留着的行，一份写一行 `forget`；`node` 不在给的行里是 `bad_input` |
| `nodes.sore_closed` | `{item, because}` → `{memories: [id]}`：关掉这一项要放下哪些记忆，排好序；不是心结自己的项（`sore-…`）是空的 |
| `nodes.sore_item` | `{items: [{id, because?}], follows?, memory}` → `{item}`：这条心结用节点上哪一项 |
| `nodes.sort_input` | `{topics?: [{id, name, aliases?, holds?}], facts: [{id, text, said?}], today?}` → `{system, schema, input, offered: [id], taken}` |
| `nodes.sort_read` | `{output, offered?: [id], facts: [id], known?: [{id, name, aliases?}]}` → `{facts: [{fact, to, …, happened?, state?, open?}], unreadable?}` |
| `nodes.sources` | `{}` → `{thirdParty}`：记忆的来源里不是谁对她说的话的那几个词（`myriad_nodes::tags::THIRD_PARTY_SOURCES`：`import`、`lookup`、`passed`、`screen`），见下「可信三档」 |
| `nodes.standing_read` | `{item}` → `{happened?, state?, open?}`：整理回答里一条事实的发生时间和状态 |
| `nodes.stands_step_input` | `{fact: {memory, text, happened?, learned?, replaced?, on?: [node]}, known?: [{text, on?}], nodes?: [{id, name?, kind?, folded}], people?: [{name, aliases?}]}` → `{skip?, system, schema, input}`：她刚记下的一条事实对「现在」做了什么，要问什么（见下「现在」）；`happened` 是 `happened.from` 那个日子字符串，不是整个对象 |
| `nodes.stands_step_read` | `{output, sync, <stands_step_input 的输入>}` → `{rows: [{id, node, kind, body}], left: [{item, itemWhose, factWhose}], setAside, unreadable?, stillSo?: [{node, item}]}`；核心规则不收的一项（文字里有控制字符、id 太长）算进 `setAside`，别的照写；`stillSo` 是给模型看过、看完仍成立的项：在事实自己所在的节点上、属于回答说的那个人、没被改也没被结束（也没被点名要改），宿主可以记下「到听说这条事实那天仍成立」；回答没说是谁的、读不懂、点名的项对不上列表里的序号、或这条事实顶替了旧的、回答却没改也没结束它节点上原有的任何一项（只起了新项，或核心自己按事实原话起一项）时为空，空时不写出 |
| `nodes.stands_build_due` | `{nodes: [{node, standing?: [{author, item?}]}]}` → `{due, nodes}`：`nodes` 是这一段的事实挂上的节点，各带它上面没被忘掉的「现在」行（已结束的也给）。回答里的 `nodes` 是其中从没有过她写的「现在」的那些，按给的顺序、各一次（同一节点给了两次，任一次算有过就算有过）；有一个 `due` 就为真。列出的节点不分种类，只有话题和人物节点会真正去问，其余由 `stands_build_input` 回 skip。按节点算，不按受众：别的节点建过不算这个建过。规则写的（`rule`）不算；给了 `item` 时，只算谁的生活的那种项（她对仓库说的 `progress` 不算），宿主应当给 |
| `nodes.stands_build_input` | `{node: {id, name?, kind?, folded}, held?: [memory], learned?: {memory: day}}` → `{skip?, system, schema, input}`；`learned` 要给 `held` 里每一条（条目上没有 `happened` 的记忆，缺了就不带日子） |
| `nodes.stands_build_read` | `{output, sync, <stands_build_input 的输入>}` → `{rows, left, setAside, dropped?, unreadable?}`；`dropped` 是读法丢掉的项按原因计数（`no_whose`、`no_text`、`rests_on_nothing`、`too_long`），只有数没有原话，供宿主记日志，空时不写出 |
| `nodes.trust_tier` | `{items: [{saidBy, author?, provenance?: {together?, typed?, verified?, answer?}, aboutPartner?}]}` → `{tiers: [seen \| heard \| counts \| null]}` |
| `nodes.under_read` | `{value?, offered?: [id], known?}` → `{to, …}` |
| `nodes.upkeep_input` | `{rows, bodies?, audience, node?, candidates?: [id], inbox?: [{id, saidBy, text, audience?, refs?}], ledger?}` → `{node?, spans?, entries?, neighbours?, candidates?, inbox?, due?, taken, local?}`；`local` 为真时这个节点被撤回、这一端是它的家，这一次整理只写 `local` 行；`refs` 是这一条还依托的授权（`grant:…`，最多 4 个；和自己的 id 相同的那项不算），从它放上节点的片段和以它为依据的东西都带上，撤销授权时按授权找得到 |
| `nodes.upkeep_read` | `{input: <upkeep_input 的输入>, run, sync, output}` → `{writes: [{id, node, kind, body, to?, takes?}], placed?, held?, fallback?, failed?, noEvidence?, failedDo?}`；`fallback` 是 `no_evidence` 时，`noEvidence` 说是哪一种（`not_given` 没给或不是列表、`empty` 空的、`not_shown` 点了没给她看的、`rests_on_nothing` 点的都没有依据、`too_many` 超过一行放得下的），`failedDo` 是那个动作的 `do`，给宿主计数；并入、拆出的那一行带 `to`（和拆出的 `takes`），调用方原样写进行的信封；`upkeep_input` 回答 `local` 时 `sync` 必须是 `local`，不然是 `bad_input` |
| `nodes.usable_in_private` | `{private, items: [{saidBy, audience, provenance?}]}` → `{usable: [bool]}` |
| `nodes.view_may_change` | `{because, known?: {partner?, her?, typed?, verified?}, heard?}` → `{mayChange, verdict: view \| heard_only \| refused}` |
| `nodes.wire_send` | `{audience, rows, bodies?, theirs?, ask?, beyond?, page?, holder, here, ledger, peerAbi, elsewhere?}` → `{batches: [{audience, rows, payloads?, withheld?: [{id, why}]}], notHeld?, tooOld?, heldBack?, more?, askLeft?}`；`page`、`beyond`、`more`、`askLeft` 见下「一页一页地发」；`here`（这一端的 id）和对方的 id（`holder.owner`）不一样是 `bad_input`（见「只在同一个 id 之间同步」；对方是子端时不查，照旧 `notHeld`）；`peerAbi` 是对方的 ABI（hello 列的最高 `logN`：列了 `log8` 是 8，`log7` 是 7，`log6` 是 6，`log5` 是 5，`log4` 是 4，`log3` 是 3，`log2` 是 2，否则 1；0 是 `bad_input`），对方读不懂要发的行时（1 读不懂并入、拆出和撤回；3 以下读不懂作者 `rule` 和 `node.standing`，是桩也一样；4 以下读不懂卡片行和带 `card` 的 `segment.line`；6 以下读不懂带 `effects`、`undo`、`icon` 或 `idle` 的卡，5 读卡和 4 一样；7 以下读不懂带 `passed` 的 `segment.line`；8 以下读不懂带 `evidence`、`refs` 或 `happened` 的 `memory.write`、`state:on_mind:*` 的任何行（是桩也一样）和第 4 版的 `state.write`；按要发出去的样子判：已忘掉或对方存不了、发成桩的卡不带正文，只按卡片行算，4 就收得了） `{batches: [], tooOld: true}`；对方不能完整存的行（`Holder::holds_row`：关于别的 id 下的伙伴）发成桩，对方的计数就没有缺口，列在 `heldBack` 里；`forget`、撤回和家的标记没有桩的写法，不发、也列在 `heldBack` 里，对方的计数在那里留下一个永远补不上的缺口（这一端以后每次同步都会再发那一端后面的行）。只在同一个 id 之间同步，给 `log.ledger` 传 `holder` 的一端不会写出这样的行，`partner.migrate` 把以前的迁走或拒绝，所以只有宿主的毛病才会有，`heldBack` 是报出这个毛病 |
| `nodes.wire_take` | `{batch, holder, peer, now, known?, members?, ledger?, epochs?, held?, elsewhere?, people?}` → `{accepted, refused?, clockAhead?, ledger, epochs, bodies?, withheld?, ask?, elsewhere?}`；批里有撤回时必须给 `ledger`；`peer` 同 `log.admit`；一直拒的行收下它的位置同 `log.admit`（`placed`；只给认得的、只说自己的种类，忘掉、撤回、不认得的种类从不），不在这批受众里的、和要回 body 却不是这一端那一行的照旧只拒 |

**在端之间**（`nodes.wire_send`、`nodes.wire_take`，M7「节点同步」）：每个主机核心都存自己的日志，节点从日志折出来；端和端之间换的是行和行的 body，不是折好的节点。

- **一批**是一个受众的行和它们指向的载荷：`{audience, rows, payloads: [{ref, data}], withheld: [{id, why}]}`，就是 `log.rows` 帧的正文，也是导出文件的一页日志。`ref` 是那一行自己的 `payload.ref`，`data` 是 body 的规范字节（base64）。行和 body 都按写它的那一端存的字节原样走，所以每一端折的是同样的字节；行上写着受众（`audience`）和写它的那一端（`origin`）。
- **发**（`wire_send`）：对方缺的行（`log.answer` 的规矩：`forget` 在前，`local` 的行永远不发），对方不能存这个受众时什么都不发（`notHeld`）。每一行都发；body 只在通过下面的检查时跟着走，不通过的这一行单独走，这一批的 `withheld` 写着为什么：对方的版本向量要数到这一行，少一行它在这一端的计数就永远停在那里。之后是对方要求再发的行（`ask`，对方 `log.vector` 的 `ask`，最多 64 个）：对方已经有这些行、缺它们的 body，这些行连同 body 再发一遍；不是这一端有载荷的 shared 行的 id 略过。每批不超过 256 行、64 个载荷、约 192 KiB（`wire::BATCH_*`，和契约 `log.rows` 的上限对照着测）。
- **一页一页地发**（`page`，链接的 `log.pages`）：给了 `page`（1 到 `wire::PAGE_BATCHES` = 16，契约 `limits.logPageBatches`）就最多发这么多批，`more` 说还有没发完的；对方的 `log.vector` 的 `beyond`（越过空缺已有的行，比如上一页最先发的忘掉）作为 `beyond` 给进来，这些行不再发，否则一页页总从同样的忘掉开始、永远翻不完。要求再发的行排在这一页缺的行后面、同样算在批数里，放不下的按顺序列在 `askLeft`，由发的一端留着、下一页再作为 `ask` 给进来。不给 `page` 就和以前一样一次发完，`beyond` 不看，输出没有 `more`、`askLeft`。一批的 `more`（`log.rows` 的 `more`，这一页的 id）由发这一页的那一端写在这一页最后一批上，核心不写，`wire_take` 收下不看，`home` 的文件页带它就拒收：页的 id、哪一页没翻完、重复的 `log.vector` 不再发、要求再发的行怎么并成下一页的 `ask`（剩下的在前、最多 64 个）、带 `more` 的批被拒收以后怎么接着翻，都是链接上的事，规矩在契约 `log.vector` 里（`page_tests.rs`：落后好几页的一端一页页收完、没有一行发两遍；中途丢了一页，从它存的位置再要，那一页整页再来、后面一行不缺；要求再发的行等有空的那一页；不给 `page` 输出逐字节不变）。
- **收**（`wire_take`）：先过 `log.admit` 的全部检查（时钟超前整批不收、信封、`local`、对象换了受众、主体不在群里、epoch 回落、忘掉的账、这一端不能存的受众），不是这一批受众的行拒收（`envelope`）；收下的每一行的 body 再过一遍同样的检查，而且必须恰好是它自己的规范字节。不通过的 body 不收（行照收，`withheld`），折叠时这一行跳过（`no_body`）。没跟着来的 body 记发的一端说的理由，没说就是 `no_body`。被忘掉的对象的行进来就是桩，body 丢掉。同一个 `ref` 出现两次、`withheld` 里的 id 不是这一批的行、或者一个 body 既带着又说扣下，都是 `bad_input`。这一端要求再发的行回来时，调用方把自己存的那几行作为 `held` 给进来：一模一样的不再过 `admit`（早就收过了，再过会被 epoch 回落挡住），只收 body；不一样的拒收（`envelope`）。
- **拒收告诉主机**（契约 `streams.event` 的 `log.refused`，两边都列了 `streams` 的连接上）：外壳了结主机发来的一批之后（收下了，整批不收也算收下了、只是什么都没并进去；或者在 `log.pages` 的连接上，带 `after` 点名了这一页），`wire_take` 回答的 `refused` 按理由数一数，每个理由发一条 `streamEvent`：`{kind, reason, rows}`。`kind` 是这一批受众的种类（`logAudiences`：`personal`、`own`、`group`），不是受众本身：受众里有人的 id。`reason` 是那一行的理由（`envelope`、`local`、`audience_changed`、`not_a_member`、`epoch_back`、`not_held`），一批最多六条。整批不收时只发一条，`rows` 是这一批的行数：`clockAhead` 是 `clock_ahead`，`wire_take` 出错是 `batch`。事件的 `id` 用这一批的 id 和理由造（比如 `rf_<批 id 的 sha256 前 16 位十六进制>_<理由>`，合 `limits.idPattern`；别截批 id 的前段，两批前段相同就成了同一个事件），不能取自行的 id：重连后同一批再处理一次，还是同一个事件。核心查得到的是字段：多一个就拒绝（`bad_frame`），`kind`、`reason` 只能是表里的，`rows` 是 1 到 256 的整数；字段里写了什么核心看不出，`id` 不取自行，是外壳的责任。不带行的 id、`detail`（它可能带着行里的话）、body 或密钥。一行都没有的批、封着打不开的批不报。扣下的 body 不算拒收，行照收。主机按设备、种类和理由计数，看「没进展」是为什么。
- **扣下有两种**（`Why::lasting`）：`no_body`（发的一端自己还没有）和 `bad_body`（路上坏了、版本不一）是一时的，`wire_take` 把它们列进 `ask`，下一次 `log.vector` 带上要求再发，每次连接每行最多要一次；其余的（`secret`、`local_ref`、`not_shared`、`no_shape`、`too_large`、`audience_tag`、`person_elsewhere`）是这个 body 自己的事，再要也一样，不要。所以保证是：**一个 body 在哪一端有，就是同样的字节**；永久扣下的 body 只留在写它的一端，那一端折得到它、别的端跳过这一行，两边折出来的差别正好是这些行，按理由列着；一时扣下的要回来以后，两边折出同样的节点（`sync_tests.rs` 丢掉一个 body、要回来再对过）。
- **body 要能走**：核心读得懂（`node.*` 里 `nodes.body` 读的十五种，或 `myriad_persona_log::payloads` 里有形状的段、记忆、心情，而且没有形状里没写的字段：核心不认识的字段它也查不了，`bad_body`；以后给载荷加字段，要等各端都钉到认识它的核心再写；原生旧的节点种类的 body 还没有形状，只发行，`no_shape`）；规范字节不超过 128 KiB（`wire::MAX_BODY_BYTES`，base64 后连同它的行放得进一批，所以一帧放得下；超了的每次都会被链接拒绝、挡住后面的行，`too_large`）；片段和记录标的受众就是这一行的受众，或是伙伴在自己私聊里说的群里的事（折叠认的同一条，`audience_tag`）；`sync` 是 `shared`（`local` 的标签哪怕在 shared 的行上也不走，`not_shared`）；引用和依据里没有本机文件或路径（`file:`、`/…`、`~…`、`C:\…`，`local_ref`；会话记录的 id `record:<会话>#<行>` 作为 id 走，记录本身留在那台机器上）；不是写在她自己受众里的人或群的节点（`person_elsewhere`，见上「人和群住在他们自己的受众里」；这样的节点的 created body 永远不出机，所以收的一端只能从发的一端说的理由认出它，而它之后的行可能在另一批里来：`wire_take` 把这一批认出的节点列在 `elsewhere`（看到的 created body，或发的一端为这个理由扣下的那一行；后一种只在收的一端自己能把这个节点 id 对上一个人或群的键时才算：`people` 里给的键、伙伴自己、这一批 body 里出现的键，在这个受众里算出的 id。发的一端怎么说都不能让收的一端扔掉普通节点的 body），调用方存下来，以后每次 `wire_take`、`wire_send` 都作为 `elsewhere` 给进去，这个节点的 body 就再也不收、不发；之前已经存了的它的 body 删掉）；她的文字里（节点的名字、片段、理由这些，载荷里除 id 以外的每个字符串）没有密钥扫描（`filter.scan_secrets`）会抹掉的东西，其余每个字符串（id、标记、map 的键，载荷的 `line`、`replyTo`、`replaces`、`by`）里没有已知形状的密钥（厂商前缀、私钥、`key=value`、Bearer 这些；只是看着随机的不算，id 和 digest 本来就像随机的）（`secret`）。写的一端写之前就该抹掉密钥，这一道是兜底：漏进 body 的密钥不会跟着 body 离开这台设备。body 读不了或不合形状是 `bad_body`，指向的载荷没有是 `no_body`。
- **合并**照 `log.merge`：并集，按 id 去重，桩赢；折叠按 `(hlc, origin, dseq, id)` 排，所以同样的行不管从哪一端、按什么顺序到，折出同样的节点（`sync_tests.rs` 把每一行单独、按全部 24 种顺序各送两遍对过）。同一项两边从同一版各改一次，折叠标「两边都改过」，两版都留着，后写的不会因为时钟晚就赢（上面「折叠」）。
- **整理标记跟着走**：`node.upkept` 是普通的 shared 行，`seen` 按设备记时钟，合并后每一端读到的都是所有标记。一行算看过，只要有一次整理看过它。只有一点要补：执笔权被伙伴强行换走、两边同时整理时，每一边的标记只盖住自己那一边的改动，合起来却什么都盖住了，「两边都改过」的那一项就没人管。所以整理队列多看一件事：头里有一项两边都改过，而没有哪一次整理（一个 `node.upkept`）同时看过它的每个当前版本，这个节点就排进来（理由记 `own`：是它自己的行还没被一起看过），直到她写一版把两版都列进 `base`，或者有一次整理同时看过两版。输出的形状不变。
- **忘掉跟着走**：忘掉是一行 `forget`，发的时候排在最前；收的一端先记进忘掉的账，同一批和以后再到的这个对象的行都只收成桩、body 丢掉，所以离线的一端回来也推不回去。并进被忘掉节点的那些，`nodes.fold` 列在 `reached` 里，只给这一端自己清理（删 `stubbed` 列的 body），不写成行：别的端从那一行忘掉和信封里的名字自己够到。
- **撤回同步跟着走**（「她的日志」›「撤回同步」）：撤回和忘掉一样排在最前。`wire_send` 按 `ledger`（这一端的账）和给的行发：被忘掉或被撤回的节点的行只发桩，从家发也一样，哪怕给的行里没有那一行撤回；撤回够到它的节点自己的行和它列出的行（`takes`），从不顺着并入、拆出去够。`wire_take` 收到撤回，没有这个节点的家的一端把它的行收成桩、body 不收；有家的照收；又要回 body 的行（`held`）也照账来。批里有撤回时 `ledger` 必填。折叠里，家折出完整的节点并带 `retracted`；别的端只有 `retracted` 一项，指向它的关系跟着消失（和忘掉一样），它列出的行也一起走。`sync_tests.rs` 对过：离线撤回（家离线时伙伴撤回、服务端同时在这个节点上写，两种同步顺序服务端结果一样，那段在服务端知道撤回以前到了家，家就留着，没到的哪里都没有它的 body）；撤回和另一台电脑上的修改同时发生（三端、两种顺序，结果逐字节相同）；撤回之后导出（家导出的日志页里这个节点只有桩和撤回）；两端都撤回，两端都是家；家先收桩后收完整的行和反过来结果一样，导入自己的导出也不丢；不认识的端、刚连上的端写的撤回照收；别的端用这一端的名字写的撤回在这里只是忘掉，`retract.home` 收不进来；撤回列出的段，在没见过那行拆分的一端照样拿走；撤回时没列出的、别的端写在并进它的节点上的行不够到（body 留着，只是在不是家的一端不显示）。
- **被撤回的节点的整理**：不是家的一端，被撤回的节点只剩 `retracted`，排不进整理。家里，它的整理（`upkeep_input` 回答 `local`）只写 `local` 行；`upkeep_read` 给 shared 的 `sync` 就拒绝；家里 `local` 的整理只给、只认这一端留着的节点，也不建节点（`create`、`split` 是 `not_allowed`：它建的节点只有 `local` 行、没有撤回，shared 的整理以后用它、或把别的并进它，就指到别的端没有的节点）。别的节点的 shared 整理不把它作为邻居、候选给出来，所以不选它作并入的目标（偏好，不是规则：别的端写了照样算数）。家里 shared 的整理把一个节点并进别处时，也不把它和被撤回的节点之间的关系带过去（带过去的那一行是 shared 的，会点名家留着的节点）。shared 的整理也看不到任何撤回够到的段和条目，不管折叠把它显示在哪（拆到没被撤回的节点里，或撤回以后它的节点被并进别处）：家留着的东西不进 shared 的文字；`local` 的整理照样看得到。结构不冻结：家里的整理也可以把它并进别处（写成 `local` 行），只是不拆它。`sync_tests.rs` 对过：撤回只够到它的节点和它列出的（一个节点离线时被两端并进两处、一段被拆了又拆、一个时钟写得早的并入，两种顺序服务端都一样）；撤回以后并进它的节点不够到，折进它、只是在别的端不显示；body 被扣下、折叠跳过的并入照信封让忘掉够到，撤回不经过它；一端先撤回、另一端后来把别的节点并进它再忘掉它，两种顺序每一端都一样；家留着的行不因为经过并入、拆出的忘掉而丢，只有直接忘掉那个节点才丢；经过并入够到的忘掉不写成行；不给 ABI 1 的一端发它读不懂的行；超过 256 行的清单分成几行撤回；家拆出去的部分在别处被忘掉，家留着的段和拆分不进 `stubbed`；shared 的整理看不到撤回够到的段（拆走的、撤回以后并走的两种）；在家里忘掉拆出的部分或并进去的节点，忘掉列出家留着的行并拿走它们，别处的忘掉拿不走、`reached` 也不列；别的端上被列出的并入成了桩，照样把没列出的段放在被撤回的节点里不显示。
- **谁能存什么**按 `myriad_persona_log::holder`（「她的日志」）：电脑只收伙伴私聊和她自己的，群和别人的私聊只在服务端，子机核心不存。

**记下的事挂在哪**（`myriad_nodes::entries`，`nodes.sort_input`、`nodes.sort_read`、`nodes.under_read`、`nodes.fact_rows`）。她长久记下的一条事实（宿主的一行记忆，存强弱和新旧）在节点里有个去处：挂在它所属的那一类的话题上，挂在它只关于的那个人自己的节点上（「关于你」，`person:<id>`），或者哪里都不挂。记忆行照旧在原处；节点上那条条目（`node.entry`）带着它的文字，`refs` 里有 `memory:<id>` 和找得到的原话（`message:<id>`……）。话题是她心上的一类事（他的植物、看病、他的工作），是一个话题节点（`minted:` 键），不是其中一件。提示词、给她看什么、怎么读回答在 `myriad_merope::topics`（整理一段聊天的提示 `chat_remember.settle_system` 也读它，所以放在这个更底层的 crate 里），`myriad_nodes::entries` 原样转出，并把答案变成节点行；这些提示是在真实模型上测过的，一个字都没改。
- 一段聊天整理完时，宿主先按这段话挑出候选话题给她看（`topics::offered`：这段话叫出了名字或别名的排最前，再按字面重合，余下的照宿主给的顺序，最多 12 个；`topics::shown` 只给 `t1`、`t2`…… 的编号、名字、别名和下面已有事实的一小段，不给 id）。她留下的每条事实都写 `topic`：`on` 是给她看过的编号；不属于任何一个、却属于一类会反复提的事时，`on` 空着，`name` 是她新立的话题名（加最多 5 个别名）；做过、有的、打算做的，哪怕只有一次，也挂到所属的那一类；只关于这个人本身、又不属于任何一类的，两样都空着（`topics::OF_A_KIND`）。只给了 `topics` 才有这一段的意思；不给，`topic` 都空着。
- 读回答（`topics::read_under`，`nodes.under_read`）有四种结果（`to`）：`node`（给她看过的那个话题，`node` 是宿主给的 id）、`start`（她新立的话题，`name` 和去重的 `aliases`；和宿主已有的话题同名、或是它的别名（`known`，`topics::goes_by`：同样的字，不分大小写）就是那一个，答成 `node`）、`about_them`（`on` 和 `name` 都空着：挂到这个人自己的节点上）、`nowhere`（没给她看过的编号，或读不出来：哪里都不挂，算已经决定，不再问；事实照样记下）。2026-11-05 以前「两样都空着」也读成不挂，现在分成 `about_them` 和 `nowhere`（`topics::Under::AboutThem`），提示没改。
- 以前记下、还没挂的事实，宿主一批最多 40 条交给她挂（`nodes.sort_input`：同一条 `OF_A_KIND`，候选话题按这批事实的字挑，`offered` 是给她看的话题 id，`t1` 在前，`taken` 是放进去了几条；`nodes.sort_read` 读回答，每条一个去处，同上面四种；回答里没给 `topic` 的那条不在结果里，留着下次再挂。回答包在代码块里、或前后有字，照样读出里面的 JSON 对象；整段读不出（没有带 `facts` 的对象）时多一个 `unreadable: true`，这一批算失败、下次再问，和「读出来了、一条都不挂」不是一回事，宿主别因为它停掉后面的批次）。
- 写行（`nodes.fact_rows`）：`start` 立一个节点：不给 `key` 是她新立的话题，键是 `minted:t` 加受众和名字（按字、不分大小写）算出的 24 位十六进制（`entries::topic_key`；伙伴私聊按固定名算，和节点 id 一样），所以同一个受众里同一个名字在哪一端都是同一个节点；给 `minted:` 键是宿主早就用这个键存着的话题（迁移）；给 `person:<id>`、`group:<id>`、`her` 是那个人自己的节点，只立一次。写出 `node.created`（她写的，种类按键），有别名再写一行 `node.revised` 的 `aliases`。或者给 `key`，挂到已有的节点上。每条事实一行 `node.entry`：文字清掉控制字符、截到 1000 字，`saidBy` 排好序，`refs` 是原话加 `memory:<记忆 id>`，没有原话就标「只有引文」；别处说的只能是伙伴自己在群里说的话。每一行的 id 由它从什么做出来决定（`nodes.row_id`：种类、节点、来源 `memory:<id>` 或键、记忆的修订），所以同样的东西再写一遍不会多出一行。宿主只在没有同名话题时才立新话题。行的信封（`node:<node>`、作者是她、时钟）由宿主照顺序写。
话题只会增、不会自己合。还把话题存在自己表里的宿主，会把挂得少（`topics::SMALL`，2 条以内）、又在上次整理之后变过的话题拿出来整理（`topics::tidy_system_prompt`、`tidy_schema`、`tidy_input`，最多 24 个，旁边再按字面挑最多 12 个别的话题）：每个话题要么保留，要么并入另一个（两个是同一类事，窄的并进宽的），要么放下（不是一类事，只关于这个人本身，下面的事实改成不挂）。`read_tidied` 读她的回答，顺着并入的链一直走到底：并进一个被放下的话题，就跟着被放下；转成一圈的，在圈里最先出现的那个话题保留。只看变过的话题，所以花费跟着新增走，不跟着总量涨。话题存成节点行以后，这件事由她的整理（`nodes.upkeep_*`）做，并入就是节点的 `absorb`（`merged`）。
要翻遍时（「哪些」「几个」），同一个话题下的事一起想起；给她的没装下一个话题的全部时，`speaking::format_not_all_here_section` 告诉她那个话题下一共有几条、给了几条，她就不会只数看到的。

- 发生在什么时候、现在怎样（`myriad_merope::happened`）：谈完整理和补挂是同一次调用，每条长期事实多答 `happened`（`{from, to, about}`，不知道时 `from` 空）、`state`（空是没有）和 `open`（没有状态时 `null`），同一条 `HAPPENED_AND_STATE` 规则，不多调用。整理时一条事实里有汉字、这段谈话里对方的话一个汉字都没有，就是回答换了语言（只看摘录不行：中文谈话也可能只摘到「iPhone 15 Pro」）：这条不收，它 `from` 里的短期记录原样留下（`chat_remember::changed_language`，只比字符；条数用 `settle_changed_language` 记日志）。读回答（`happened::read_standing`；整理时 `chat_remember::parse_settle` 放进 `Lasting::standing`，补挂时 `topics::read_sorted_standing`、`nodes.sort_read`，别的端读整理回答用 `nodes.standing_read`）宽松：缺了、读不出、日子不对、状态超过 16 字都当没有，`open` 只跟着状态；事实照样记下。`nodes.fact_rows` 把它们写进条目（不成立的去掉）。补挂时宿主可以给每条事实哪天记下的（`said`）和今天（`today`），这样只写了月日的事实也能放到对的年份；都不给时输入和以前一个字节都不差。
- 谈完整理的回答分清「变了」和「收回」（`chat_remember::settle_schema`，`parse_settle` 读成 `Settled`）：每条长期事实自带 `replaces`，原样抄它说明已经变了的已知条目；被收回的已知条目（整条或一部分）放在顶层 `tookBack`，每项 `{entry, said}`：`entry` 原样抄那条，`said` 是这一段里对方收回它的那句话的序号（从 0 起，按 conversation 的顺序）。`parse_settle` 多一个参数 `said_by_them`（这一段每句话是不是对方说的），读成 `TookBack { entry, said: Option<usize> }`：序号超出范围、指向自己说的话、不是整数、缺了，`said` 都为空，宿主据此只能退役、不能再确认（再确认要用那句话问第二次）；只给条目字符串的旧写法也照收，`said` 为空。「变了」不是收回，只写在说现状的那条事实的 `replaces` 里。只收回一部分时，另由一条长期事实留下其余部分并在 `replaces` 里写那条。都只认已知条目；一条已知条目只算被第一条说它的事实替换，被替换的不再同时算收回。旧形状（整个回答只有一个顶层 `replaces`）读成没有：照旧读会把收回记成被第一条事实替换，没有长期事实时收回就丢了。宿主把 `tookBack` 当收回（退役、没有替代），`replaces` 挂在各自的事实上。没收下的事实（摘录对不上、换了语言、太长、超过上限）替换不了什么：它点名、又没被收回的条目照旧留着，只给条数 `Settled::unkept_replaces` 记日志；部分收回的那条事实没收下时，整条按收回放下，不会原样留着。每条事实的 `replaces` 缺了或不是列表，当作什么都不替换，事实照收。
- 收回的第二次判断（`take_back_check`）：模型判成的收回，记忆马上退役、读时藏起来（可以恢复）；节点上靠着它的东西要忘掉（不可逆）之前，先用这道短题再问一次。输入只有对方那一句话和被收回的那一条（`input(line, kept)`，空白合成一个空格，分别截到 1200 字和 600 字），不给别的上下文。系统提示是 `system()`，回答的 schema 是 `schema()`：`{"says": "takes_back" | "takes_back_part" | "changed" | "neither"}`。`takes_back` 是整条收回；只收回一部分是 `takes_back_part`；那一条说了不止一件事、而那句话没说清是全部（只说「当我没说」），也答 `takes_back_part`，往不忘的一边靠。部分收回时，留下其余部分的那条事实要是收下了，这一条只算被它替换，根本不会问到这里；会问到这里的部分收回，是那条事实没收下、整条按收回放下的情况，其余部分哪里都没留着，所以节点上的东西不能忘。`read` 读回答里的 JSON 对象（包在代码块里、或前后有字的也读），读成 `Says`；读不出、`says` 不是这四个值之一，都当作没有回答。宿主只在 `takes_back` 时才忘掉节点上的东西；`takes_back_part`、`changed` 和 `neither` 只退役、节点不动；没有回答时宿主自己决定重问几次，问不出结果就只退役。题和解析放在核心，各端用同一道题，各自确认、各自决定存不存根。

**她别的记忆挂在哪**（`myriad_nodes::hang`，`nodes.hang`、`nodes.sore_item`、`nodes.sore_closed`、`nodes.row_intent`、`nodes.row_intent_status`）。聊天整理出的事实由她判断挂哪（上面）；别的来源写的记忆行，挂哪、挂成什么由来源定，每一端一样，不问模型。

| 来源 | 私聊 | 群 | 她自己的 |
| --- | --- | --- | --- |
| `about_me` | 「她自己」上的条目，`partner` 说的 | 「她自己」上的条目，`other_person` 说的 | 不挂 |
| `us` | 「关于你」上她的看法 `us` | 不挂 | 不挂 |
| `lands` | 「关于你」上她的看法 `lands` | 群节点上的条目，`other_person` 说的 | 不挂 |
| `sore` | 「关于你」上没收尾的事 | 那个人在这个群的节点上，没收尾的事 | 不挂 |
| `bit` | 「关于你」上的条目，`her`、`partner` | 群节点上的条目，`her`、`other_person` | 不挂 |
| `group_day` | 不挂 | 群节点上的经历，`her`、`other_person`，那一天 | 不挂 |
| `jargon` | 不挂 | 群节点上的条目；依据里有 `told`（是 null 也算有）是 `other_person`，没有是 `her`、`other_person` | 不挂 |
| `narrative` | 不挂 | 不挂 | 「她自己」上的经历，`her`，那一天 |

- 别的来源都不挂。只有一个例外：`chat` 的行接替了一条因 `forgiven` 退役的心结，就是把那一项关掉（`closed: true`）。
- **看法要有算数的依据**：只有她自己的话（`speaker` 是 `agent`），在一个人的私聊里或她自己的受众里，才当得了看法的依据；不算数就改成条目，回答里已经是 `as: entry`，宿主不用再判。所以群里的 `lands` 总是条目。
- **日子**：`day` 从依据的 `day` 读，依据里没有才从 `day_<日期>` 这样的行 id 读；依据里有、但读不懂就是没有日子，不再看 id。`from`、`to` 是那天在 `zone` 里的零点到第二天零点；零点有两个时取早的，哪一头的零点被跳过就只给 `day`。
- `evidence` 是这一行存着的原样字符串，不是合法 JSON 就当没有，不拒收。`person` 是这一行说的那个人在这个受众里的键（`person:` 后面那段），没有就不给；要用却没给就不挂。
- **`text` 没截、没扫密钥**：叫法会拼进去，所以宿主要对回来的整句先扫密钥再截。控制字符是删掉（换行留着），不是换成空格。
- **宿主管的**：什么时候挂；前一行是谁（被这一行接替的里面，心结优先，再最近更新的，再按 id）；新节点叫什么；行 id 和 `base`；放下心结时写什么。`bad_input` 就是这一行没有去处，不影响别的行：受众读不懂、`zone` 不认识、行没有 id 或来源、算出的键不能在这个受众里（一个群号里有空格）。
- **心结用哪一项**（`nodes.sore_item`）：`follows` 是 `nodes.hang` 给的。按给的次序取第一个 id 以 `sore-` 开头、依据里有 `memory:<follows>` 的项；`because` 是这一项每一版的依据合起来（改写会换依据）。没有就是 `sore-` 加 `follows`（没有 `follows` 就是 `memory`）里的字母、数字、`-`、`_`，截到 64 字。各端的编号要是同一种写法才对得上。
- **关掉一项**（`nodes.sore_closed`）：给出它依据里的记忆；其中哪些是心结、还在不在、放下时写什么，是宿主的事。
- **心事和愿望**（`nodes.row_intent`、`nodes.row_intent_status`）：`thread`、`want` 的行另外也是她的意图。心事说成「关于什么 — 要说什么」，依据里有读得懂的 `due` 就到期，不管有没有写关于什么；愿望没有到期。文字截到 1000 字。退役时：原因是 `intent_<状态>` 就照那个状态（`waiting` 不算）；心事 `reached_out` 是说了，`taken_up` 是完了；愿望只有 `came_true` 是完了；其余都是放下。能不能成为意图仍由 `nodes.intent_admit` 定；意图的 id、依据、同时最多几条由宿主定。

**「现在」**（`myriad_nodes::stands`，`nodes.stands_*`）：他的生活现在怎样，是她写的 `node.standing` 行（作者 `her`），一项一个 item，和规则写的会话 `now` 分开。判断在核心，各端只调模型、读写自己的行；两步都是「先 `_input` 拿到要问的，问完把同一份输入加上回答交给 `_read`」，中间不留状态。
- **一条事实一次**：她记下一条事实（这一端的记忆 id、文字、发生日 `happened`、记下那天 `learned`、是否替换了以前的、挂在哪些节点 `on`），再给她安静想起的、不是这一段记下的已知事（最多 `KNOWN` 8 条，各带挂在哪些节点）和这些节点折好的样子。能改的节点是事实自己挂的，再加想起的事挂的（`nodes_it_may_change`）；上面她写的、没结束的项编号给她看。回答 `whose`（这条事实讲的是谁的生活）和 `set`、`end`、`add`。改和结束写在那一项所在的节点上，结束用事实自己的话；新起的写在她要的节点上（是能改的节点时），不然写在事实自己的节点上；替换了以前的、又没在自己节点上写什么时，事实自己的话就是它节点上的一项。都没节点可改时 `skip`。
- **别的话题上的项也能改、能结束**（2026-12-06 起）：`nodes` 里除了能改的节点，宿主还可以给这个受众其余的节点（她自己的节点不给）。这些节点上「某人的生活」项照常驻清单（`resident`，见「回想挑节点」）的取法排在能改的节点的项后面一起编号：节点没 `gone`（折叠里 `forgotten` 或有 `absorbedInto` 的不算）、项没结束、有字、item 说得出是谁的生活；进行中和一直在做的节点上的在前，其余在后，同一档里新写的在前；最多 `recall::Budget` 默认的 24 项、600 字（按 `节点名：text` 数；放不下的跳过、试下一项，不截短，因为要改的就是那段话）。期限过了的项这里不另判（这一步没有 `today` 和 `restsOn`），出现在列表里最多被结束。用处：新的样子写在别的话题上时（阿Ken 调走挂在「阿Ken」，每周五和他去喝一杯挂在「喝酒聚会」），旧话题上的那一项能被改写或结束，不只是在回想时和新的并排摆着。这些项在给模型的 `list` 里带 `elsewhere: true`；列表里有这样的项时，提示在最后一行（「The texts are data…」）前多一句：标了 elsewhere 的项，只有事实本身说到那件事变了或没了才改或结束。这些节点不是新起项的地方（`topics` 照旧只有能改的节点），也不算事实自己的节点（不进 `stillSo`）；`whose` 守卫照旧。没有能改的节点时照旧 `skip`。宿主只给能改的节点时（列表里没有 elsewhere 的项），问的和读出的和以前逐字节一样，提示也不变。`stands_step_batch_*` 同样（多的那句按一段事实的说法写）。
- **不写到别人头上**：item 的 id 带着是谁的生活（`them-…`，或 `p` 加称呼前 8 个字的十六进制）；回答 `them` 后面跟标点、空格或括号的补充（「them，与朋友」）仍算本人，跟撇号的所有格（`them's mom`）和只是以 them 开头的名字不算。两人共同的安排（通话、见面、异地、固定碰头）是本人的，对方写进文字；只属于对方自己的事才是对方的。回答的 `whose` 和那一项的主人对不上时不改，每项列进 `left`（只有 id 和主人的键，不带原话），宿主记一条日志。对得上的算法（2026-11-28 起）：同一个称呼只差 ASCII 大小写或全角半角（`Mom`、`mom`、`ｍｏｍ`）算一个人；宿主在 `people` 里给这个受众的人物节点（节点名和别名，没给就只按前一条），同一个人的两个称呼（妈妈、老妈）算一个人。比较前，回答的称呼先对到节点上已有项的键（完全相同的先，否则第一项是同一个人的），没有就用那个人物节点的名字的键，新起的项也用它。别的都不算：不做模糊匹配；一个称呼同时是两个人物节点的名字或别名时，它谁都不是，也不按大小写并到任何一个，两个人永远不会被当成一个。`people` 可以不给，旧的输入照旧收；`stands_step_batch_*` 同样。
- **since**：先用事情发生的日子，没有就用记下那天；从已知事建出的一项取它依据的那些记忆里最晚的一天。不是日子（`上周`）就不写。
- **先建一遍**：这一段的事实挂上的节点里，从没有过她写的「现在」的那些（`stands_build_due`；站长的私聊一开始就有规则写的会话 `now`，不算；她的项已结束也算有过，不重建，免得把结束了的又立起来），在读这一段的事实之前，话题和人物节点按上面她还记着的记忆（宿主去掉被取代、淡了、忘掉的，也去掉这一段刚记下的：那些由上一步当新的读）各问一次。每条记忆带它发生的日子，没有就带她记下的那天，不是它挂上节点的那天（以前的记忆迁上节点就是迁移那天）。建出的一项依据哪几条记忆、取最晚的日子。问过却什么也没建出的节点（上面没有在进行的事）仍算没有过，下次再有事实挂上它时会再问一次：花费只跟每次碰到的节点有关。
- **行**：`rows` 是检查过的 `node.standing` 正文，`sync` 照宿主给的（日志关着时是这一端的 `local`，各端都读得懂以后是 `shared`）。同一项两端各改、又互相没看到时照所有头字段的办法折成 `bothChanged`；两端各自建出的项 id 不同（记忆 id 不同），不会互相盖掉，所以「先建一遍」只建上面从没有过她的项的节点。同步打开前两端已各建过的，同一节点上会有两项说的是同一件事：一条事实一次的提示里照实告诉她同一话题上的项可能是两台设备同步前各自写的、两条可能说同一件事，都摆在她面前；要不要结束其中一条由她判断，不写成指令。

**回想挑节点**（`nodes.pick`，`myriad_nodes::recall`）：她回话之前想起哪几个节点、每个带哪几条。条目照旧由宿主自己排（最相关的在前；这句话找到的标 `named`，只是补位的不标）；退役的（被取代、淡了、忘掉的）宿主先去掉再给。`nodes` 是这个受众的节点（`gone` 是忘掉了或并进别处了，条目的 id 是记忆行的 id，没有就是条目行的 id；在 Rust 里 `PickNode::of` 从折好的节点算）。
- **挑节点**：只有标了 `named` 的条目能把它的节点带进来（补位的不是这句话要的）。进行中和一直在做的先，歇着的其次，做完和放下的最后；同一档里按它第一条 `named` 条目排在第几。没了的节点永远不挑；做完和放下的只有被直接找到时才来（任何节点都只能这样被挑），排在还在进行的后面。这个人自己的节点（`aboutThem`）和她自己（`her`）不挑：前者有自己的位置，后者的头宿主每次都带。最多 `budget.picked`（默认 3）个。
- **「现在」排第一**（`node.standing`）：挑中的节点和这个人自己的节点，没结束的「现在」带上（`picked[].standing`、`aboutThemStanding`，是 item），放在条目前面，不占条目的名额。排名从来找不到它们：它们就是现在怎么样，条目只是讲到过。顺序：依据（`because`，`memory:<id>`）里有这句话找到的条目的在前，其余新的在前。每个挑中的节点最多 `budget.standing` 项（默认 8＝常驻那张 24 项的预算分给 3 个挑中的节点），这个人自己的节点最多 `budget.resident` 项；多出来的不截短、不丢掉不说，而是返回条数（`standingLeftOut`、`aboutThemStandingLeftOut`），宿主照实说一句还有几条。这个数是多出来的全部；多出来的照常可以进下面的常驻清单（`resident`），所以宿主显示常驻清单时，要扣掉 `resident` 里 `node` 是这个节点的项（已经带上的从不进常驻，那些一定是多出来的），剩下的才是她这次看不到的；不显示常驻（比如群里）就照数说。依据：评测保留的 331 份记忆里 9,566 个节点，97% 不超过 4 项、最多 8 项，平常不会碰到上限；它只拦住一个话题聊了几个月、「现在」越积越长的情况。（2026-11-16 起：之前全部带上、没有上限，也不看这句话找到了什么。）
- **常驻「他现在的生活」**（`resident`）：每次都带，不看这句话找到了什么。原因是这句话找到的节点上可能只有旧状态，新状态写在别的节点上。从所有没 `gone` 的节点里取（她自己的节点 `her` 除外，它的头宿主每次都显示）：没结束、有字（`text`）、item 说得出是谁的生活（规则写的 `now`、仓库的进度行都不算）、上面挑中的节点和这个人自己的节点已经带上的不重复，每个 item 一次。活跃和进行中节点上的在前，其余在后；同一档里新写的在前。最多 `budget.resident` 项（默认 24）、`budget.residentChars` 字（默认 600），按宿主显示的样子算（`节点名：text`）。放不下的那条跳过、接着往下放；单独一条就比整张预算还长的，截短到剩下的地方、最多整张的一半（以 `…` 结尾，至少留 12 字，留不下就跳过），不让清单因为一条太长变空，也不让一条占掉其余所有的地方。宿主显示 `resident[].text`（截短过的就是截短后的）。跳过几项（`residentLeftOut`，含超过条数的）、截短几项（`residentCut`）一起返回，宿主只记数。没带 `text` 的项从不进清单。群里不显示，由宿主决定。（2026-11-15 起：之前是第一条放不下就停，输出没有 `text` 和两个计数。）
- **到期的「现在」**（2026-11-15 起）：宿主给每项带上它当前这一版依据的记忆（`restsOn`：每条记忆说的事的 `from`/`to` 和她记下那天 `learned`），再给 `today`。依据的记忆全都说到记下那天之后（它说的事最后那段——`to`，没有就 `from`；日、月或年——整段在记下那天之后：计划、期限、记下时正在进行中的出差），这一项就在其中最晚结束的那段到期（`stands::due_of`；同一个月里的一天和这个月，算这个月）；过了那天（`today` 晚于它；月、年要整段过完）它就不再算现在的样子，挑中节点的「现在」、这个人自己节点的「现在」和常驻清单都不带。依据里有一条在记下那天之前就说完了的、记下那天正落在它说的那个月或那年里的（可能早就如此）、或日子不全，就不到期，一直算数直到被改。只在读的时候判断，不写行，所以忘掉连带和同步都不受影响。不带 `restsOn` 或 `today` 的调用，没有一项会到期。
- **每个节点带哪几条**：先是排进来的、在它上面的条目（按排名），再按新补满，最多 `budget.entries`（默认 3）条。
- **关于这个人**：他自己节点上的条目，排进来的先，再按新，最多 `budget.aboutThem`（默认 5）条。
- **`loose`**：排进来、上面都没带出的条目，按排名：没挂节点的、节点没被挑的、超出一个节点名额的。宿主照以前带记忆的办法带出，排进来的什么都不丢。
- **翻遍时**（`thorough`）：标了 `named` 的条目的节点，按各自第一条的排名（上面挑过的也再来一次），一个个按新补上还没带出的条目，合计最多 `budget.together`（默认 24）条；每个过一遍的节点都写带出了几条（`shown`）、一共几条（`of`），给 `format_not_all_here_section` 用。
- 默认值是原生的（`NodeRecall.Budget.chat`：3 个节点、每个 3 条、关于你 5 条）和站点的（翻遍时再多 24 条）。

**列全一类**（`nodes.range_dates`、`nodes.list`，`myriad_nodes::listing`）：问「哪些」「几个」时由代码列，她只判断每条算不算，不再让她读几十条文字自己数。一件东西（一件要取的衣服、一个项目、一笔花费）是那一类话题节点上的一条条目，不是一个节点。
- **时间范围**：回想判断那一次（`remembering.system`，就是答 `thorough` 的那一次）多答一个 `range` 和 `open`（`happened::RANGE_RULE`）。`range` 的 `how`：`this`（这一天、周、月、年的整段：今年以来、这个月）、`previous`（这一个之前的 `count` 个整周、整月、整年：上个月、前两周、去年）、`past`（到今天为止最近 `count` 天、周、月、年：最近三周、这几天）、`dates`（`from`、`to` 各是天、月或年，可以只给一头：十月、九月以来）、`none`。周从周一算。`open` 是只问还没结束的（`true`）还是只问已经结束的（`false`）。只在 `thorough` 时才有，读不出就是没有（`remembering::parse`；别的端用 `remembering.read`，schema 是 `remembering.schema`）。`nodes.range_dates` 按宿主给的 `now` 和她的时区算出今天，再换成具体的第一天和最后一天（`happened::Range::dates`），不读钟。
- **列出来**（`nodes.list`）：`nodes` 是这一类的节点和它们的条目（`gone` 的跳过；在 Rust 里 `ListNode::of` 从折好的节点算，原话由宿主补：只给对方自己说的话）；退役的宿主先去掉。按同一行记忆（没有就是条目自己的行）算一件，同样的文字加同样的原话也算一件（只是同一句原话不算：一句话可以说两件事），互相连着的都并成一件，最新的那条代表它，它没写的发生时间、状态、原话从旧的补。按新取最多 `limit`（默认 80）件，`looked` 是看了几件，`of` 是一共几件。给了 `from`/`to`：发生时间完全落在外面的去掉（`outside`），部分落在里面的标 `partly`，完全在里面的 `in`，没写发生时间的留着标 `unknown`，让她按内容和哪天说的判断。给了 `open`：已知是另一种状态的去掉（`otherState`），没写的留着。按发生时间（没有就按哪天说的）从早到晚排；`said` 是按她的时区哪天说的。原话只在有用时附（不为空、事实里没有原样包含它），最多 160 字（`speaking::THEIR_WORDS_CHARS`）。
- **作答规矩**：`section` 是她作答前读的那一节（`speaking::format_listed_section`，每条 `speaking::listed_line`）：看了几件、一共几件、按什么时间和状态去掉了几件，然后一条条列出；里面带 `speaking::LISTED_RULE`：清单给出时就照着数，给出最可能的答案，拿不准的那一项单独说明。站点和原生作答、以及记忆测评（站点 `tests/merope/memory-bench.json` 的作答提示读的 `goingThroughAll`）都放同一节，所以规矩只写在这里一次。她什么都没记这一类时没有这一节。

## 卡片（`nodes.card_id`、`nodes.card_check`、`nodes.cards_fold`）

她在和主人的私聊里放到主人面前的一件事：程序能核对的事实、她的看法、主人能怎么回答。规则在 `crates/myriad-nodes/src/cards.rs`。

- **是她日志里的行**，受众 `personal:<主人>`。`card.version` 是卡现在的样子（Latest：日志顺序里最后一行就是这张卡，之前的是历史），作者是她或 `rule`（规则写的卡不需要执笔权，`rule` 只能写节点之外的这一种）；`card.answered` 是主人的回答，作者只能是主人。她的一条消息用 `segment.line` 的 `card` 带上卡：话和卡是一条消息，话可以没有。同一张卡出现在几条消息里时，整卡画在最新的那条，更早的收成一行。
- **开放**：`kind`、`scene` 是开放的词（小写字母、数字、`_`，最多 32 字节）。不认识这个 kind 的一端照通用样式画 `title`、`facts`、`actions`，新的卡不用等各端发版。开放的是这两个词，不是字段：卡的每一层都不收没列出的字段，给卡的任何一层加字段都要升 ABI（和别的行一样，见 `wire` 的字段表）。第一版的 kind 是 `decide`、`nod`、`progress`、`status`，scene 是 `agents`。
- **一件事一张卡**：同一 scene、kind、节点的卡永远是同一个 id（`nodes.card_id`：`card\u{1f}scene\u{1f}kind\u{1f}subject` 的 sha256 前 16 字节，前缀 `c_`），新的一版替换它。不关于节点的卡由写它的一端起 id，以这一端的名字开头（`<origin>_…`），各端不会撞。id 是 1 到 80 字节的字母、数字、`_`、`-`、`.`。
- **字段**（卡的每一层都不收没列出的字段：卡里每个字符串都按名字查过）：`title`（不空，最多 60 字）；`state`（可空，就是 `node.standing` 的那组状态词）；`facts`（最多 8 条，每条 `text` 不空、最多 120 字，`ref` 是它说的节点或会话）；`view`（她的话：`text` 最多 1000 字，`because` 是 facts 的编号，从 1 起、不重复、落在 facts 里；`leans` 可空，是她倾向的那个 action 的 id，必须是这张卡上 `open` 以外的一个，各端把它画成主按钮）；`actions`（最多 5 个，`id` 是词、不重复，`label` 不空、最多 40 字）。`open` 是保留的 action：打开卡说的那个会话，不写回答。
- **回答会带来什么**（ABI 6 起，都可空，没有就不写，旧卡字节不变）：每个 action 可以有 `effects`（最多 4 条，每条 `{text, good, because?, count?}`：`text` 不空、最多 40 字；`good` 是得（`true`）还是失；`because` 是它依据的 fact 编号，从 1 起、落在 facts 里；`count` 是 `{hits, of}`，`of` 在 1 到 20，`hits` 不超过 `of`）、`undo`（`false` 是做了就撤不回，各端要按住才算数；不写是她没说）、`icon`（一个词，给它的图；不认识的词各端画 label 的第一个字）。`open` 不带 `effects` 和 `undo`。卡可以有 `idle`（没人回答会怎样，不空、最多 120 字），只在这张卡在问什么时才有；`nodes.look_settled` 把它去掉。`effects` 的文字和 `idle` 过密钥扫描，`icon` 和 id 一样查。哪些卡算带了这几样，是 `cards::says_more`；`cards::plain` 去掉它们，给只认 ABI 4 的卡的地方用。宿主存、发的是 `nodes.card_check` 回的 `card`，不是给它的那一份：回的那一份不写空的字段，给的那一份里一个 `"idle": null` 或 `"effects": []` 也会让这张卡只能发给 ABI 6。`leans` 和放宽的两个上限是 11-13 在 ABI 4 里原地补的，没有升 ABI。理由：线上站点早于 ABI 4，日志同步没开；卡的另一条路是 `conversations` 帧（`cards` 能力），那时还没有子端在 hello 里列 `cards`，站点在任何子端列它之前钉到这一版。代价是回不去：这一版写的卡（带 `leans`、长 label、5 个 action）和带 `choices` 的会话，更早的 ABI 4 核心都读不了。以后再改卡的字段照上一条升。
- **只放事实**：卡里没有对话原文。title、facts、view、label 过密钥扫描，id 和 ref 过路径和已知密钥的检查（和别的正文一样，在 `nodes.wire_send` 里；`nodes.card_check` 写之前先查一遍，查不过的理由按字段给）。卡超限或查不过时，宿主照常发她的那句话，并记下拒收的理由。
- **还等主人**（`nodes.cards_fold`）：最新一版有 `open` 以外的 action，并且这一版之后没有回答它的回答。回答只算在它点的那一版上（`version` 等于那一版的行 id），必须在那一版之后，并且是那一版的一个 action（`open` 不算）；主人在旧版上点的回答，哪怕晚到，也不关掉他没见过的新版。调用方先把忘掉吸收进行里再给（和折叠日志一样），忘掉了最新一版，上一版就重新是这张卡。卡说的事不再需要主人时（主人在会话里直接答了、会话往下走了或结束了），写它的一端写一个新版本：没有 action 或只剩 `open`，`state` 写它现在的样子，卡就不再等。正文缺了或查不过的一版跳过，上一版照旧。

| 调用 | 输入 → 输出 |
| --- | --- |
| `nodes.card_id` | `{scene, kind, subject}` → `{id}`；`subject` 必须是 `node:<id>` |
| `nodes.card_check` | `{card}` → `{card}`：写之前查一张卡（形状、字段、词、id、上限、依据、密钥）；查不过是 `bad_input`，理由说是哪一项 |
| `nodes.cards_fold` | `{rows, bodies}` → `{cards: [{card, version, answered?, waiting}]}`：每张卡现在的样子，最新的一版在前；`version` 是最新一版的行 id，`answered` 是它之后的回答 |

### 会话判断出的卡（`nodes.look_card`、`nodes.look_status`、`nodes.look_settled`）

她看站长的会话时出的卡，scene 是 `agents`，规则在 `crates/myriad-nodes/src/look_cards.rs`。看会话的可能是站点，也可能是 Mac，所以卡在 core 里生成，哪一端出的都一样。

- **facts 由程序说**：从设备报来的会话字段生成（会话和仓库、谁派的活、现在怎样、站长上次亲自发话、改了哪些文件、测试和构建、反复出的错、改了别的会话刚写的内容），不放任何对话原文：站长、会话、别的会话说过的话都不是 fact。会话做完一轮只说「做完了这一轮」：设备只知道它没有停下来提问，正文里有没有问站长不是程序能说的（她判断为要站长定时，卡上不会有一句相反的事实）。文字按传入的 `language`（站长的语言）出：简中、繁中、英、日、韩、法、德，别的语言用英文。
- **她的依据落到 facts 上**：判断里的 `because` 是材料的编号，按材料那一条的类别换成说同一件事的 fact 编号；别的会话、她的记忆、她以前说过的话不是这张卡的 fact，换不过来的就不列。
- **标题说这张卡是什么**：先说卡在等站长什么或会话到了哪一步，再是会话的名字（会话的标题；没有标题时是「哪个仓库里的哪种会话」），最多 60 字，超出从名字的末尾截。`decide` 是「要你定：…」，`nod` 是「等你点头：…」；`look_status` 和 `look_settled` 按会话现在的样子：做完了、卡住了、接着在做、又在问你（问的已经不是这张卡说的事）、没有动静。按站长的语言出，七种语言都有。各端不用再给标题补上卡的种类。
- `nodes.look_card` 的回答键：
  - 会话给了选项（`now.session` 的 `choices`，宿主的 welcome 列了 `now.choices` 设备才报）：就用这些选项，文字照会话给的，先过密钥和证件号扫描（抹掉的地方留标记）、压成一行、超过 40 字截断并以「…」标出；id 是 `choice_<会话里的序号>`。她倾向的那个（判断里的 `leans`）排第一，并写进 `view.leans`；她没有倾向、或说替站长答不了时不标，按会话的顺序排。不加通用的「按建议办」。
  - 会话没给选项（开放问题）：她的建议是一个能照办的回答时（判断里的 `answers`），加一个 `agree`（`decide`）或 `ok`（`nod`），并写进 `view.leans`；否则只有 `open`，这张卡也就不算等站长（站长在会话里答）。
  - 截断后撞成同样文字的两个选项，后一个前面加上它在会话里的序号。她没有看法（`view` 为空）时不标倾向、不重排。
  - 宿主要把 `nodes.look_input` 给的 `material` 原样（含 `choices`）交回 `nodes.look_read`：少了 `choices`，她的 `leans` 都读成 null。
  - 点了选项只是站长的回答，记成 `card.answered` 告诉她；把答案送回会话不在契约里。
  - 最后都带 `open`。判为不用管的（`no_need`）没有卡，是 `bad_input`。id 是 `nodes.card_id {agents, kind, node:<任务节点>}`。
- `nodes.look_status`：会话做完或失败时出一张 `status`，只有 `open`，不等站长；别的时候 `card` 是 null。
- `nodes.look_settled`：会话没经过卡就往下走了（站长在会话里答了、它接着做了或结束了），卡的下一版：facts 和 `state` 按会话现在的样子，依据和 `view.leans` 清空，只留 `open`，卡不再等站长。

| 调用 | 输入 → 输出 |
| --- | --- |
| `nodes.look_card` | `{task, told, judgment, material, change, at, language}` → `{card}` |
| `nodes.look_status` | `{task, told, at, language}` → `{card}`（不是做完或失败时为 null） |
| `nodes.look_settled` | `{card, told, at, language}` → `{card}` |

### 仓库的进度（`nodes.look_progress`）

她看会话变化时，顺带给这批变化涉及的每个仓库各说一句「现在」：做完了什么、在做什么、什么在等站长。这句话是她的，不是规则写的。规则在 `crates/myriad-nodes/src/look_progress.rs`。

- **问法**：`nodes.look_input` 的材料里多了 `repos`，按在变化里出现的先后列出这批变化的仓库，每个带 `key`、`name` 和属于它的变化编号。提示里写成 `R1 «name»: changes 1, 2`。她的回答多了 `repos: [{repo, now}]`（`repo` 是 R 后面的编号）。
- **读法**：`nodes.look_read` 读 `good` 时，多给 `repos: [{key, name, text}]`。`repos` 一句一句读：读不出的一句（编号不在材料里、话为空或不是字符串）跳过，不连累整份回答；编号写成 `R1` 也认；同一个仓库只取第一句。宿主要把 `material` 原样交回（含 `repos`），否则读不出。
- **写下和出卡**：`nodes.look_progress` 由宿主对每一句调一次，返回 `{node, row, card}`。
  - `row` 是仓库节点上一行她的 `node.standing`：item 是 `progress`，`saidBy` 是 her，盖在 `base` 之上，依据是今天动过的这个仓库的会话（今天一个都没动就用知道的全部），再加上告诉过的这个仓库的会话所在的每个授权（`grant_ref`，一个不落：忘掉其中任何一个授权，这句话就跟着忘掉）。宿主用她的执笔权写，作者是她。她的这一项不是谁的生活，不算 `stands_build_due` 里「她写的现在」。
  - `card` 是 `progress` 卡：
    - id 是 `nodes.card_id {agents, progress, node:<仓库节点>}`，标题是「进展：」加仓库名（按站长的语言）。
    - facts 是程序按 `since`（站长这一天开始的时刻）以后告诉过的这个仓库的会话数出来的：做完、在做、在等你、卡住各几个，今天反复出过几处错（同一个错达到 `repeated_error_at` 次才算反复，和别处一样；每处只算一次：会话报来的次数分不出哪天），今天最近一次测试通过、没过各几个。没有会话动过时只有一条「今天这里还没有会话动过」。
    - view 是她那句话，没有按钮，不等站长。
- 别的仓库的会话不算；一个会话也没告诉过、或者她的话为空，都是 `bad_input`。

| 调用 | 输入 → 输出 |
| --- | --- |
| `nodes.look_progress` | `{audience, key, name, text, base?, sync, told?, since, at, language}` → `{node, row, card}` |

## 交办（`handoff.*`）

她在聊天里以自己的身份说话；要办事时在回复末尾单占一行写 `[[work: …]]` 交给助手。交出去的每一件按对话编号（`#1`、`#2`……），几件可以同时办；之后给某一件的话写 `[[work #N: …]]`，`[[stop #N]]` 只停那一件。规则在 `myriad_merope::handoff`，取自站点 2026-11-02 的 `delegate.rs`、`channel_work/works.rs`、`agent/panel_work.rs`（只挪不改）；跑各件、存各件、计时和投递仍各端自己写。

| 调用 | 输入 → 输出 |
| --- | --- |
| `handoff.split` | `{reply}` → `{spoken, handOffs}`：她的标记从回复里拿掉，按写的先后给出 `{kind: "new", text}`、`{kind: "to", work, text}`、`{kind: "stop", work}`。`work`、`stop` 不分大小写，后面只能紧跟空白、`#`、`＃`、`:`、`：` 或直接结束，`[[workers]]`、`[[stopwatch]]` 不是她的标记、原样留着；写坏的自家标记直接去掉、不说出来；拿掉标记后那一行只剩空白（含 CRLF）就连同那一行去掉；同一回复里同样的新件只算一件，给某一件的话（`to`）照写的次数和先后都给出。拿掉一个标记后从头再找，套在另一个里面的（`[[[[stop #1]]work: …]]`）也拿得干净；别人的标记（贴纸、换装）留在原处；没写完的标记留给流式显示扣住；指令最多 500 字 |
| `handoff.result_text` | `{text}` → `{text}`：帮手的结果拿给她读之前，只拿掉她的标记里读得出意思的（新件、给某一件的话、叫停），只剩空白的那一行跟着去掉；写错的（`[[work 买菜]]`、`[[Work log]]`）和别的内容一字不动，代码块里的空行也不合并。这只是这一步的输出：各端再拼进她读的对话时（站点会把连续空行并成「 / 」）不归这里管 |
| `handoff.stands` | `{stopped?, question?, unheardQuestion?, underWay?, progress?, result?, begun?}` → `{standing}`：叫停优先；对方看过的问题先于重启留下、谁也没看过的问题（那件算 `cutOff`，`by: "restart"`）；`begun` 是 `yes`（默认）、`notYet`（刚交出去，运行在路上：`starting`）、`never`（运行从没开始：`failed`，`why` 是「没能开始」），由各端按自己的计时判断 |
| `handoff.line` | `{piece, now}` → `{line}`：她看到的一行，`#2「查明天东京天气」在办，已办 3 分钟（60%）` 这类 |
| `handoff.shown` | `{pieces, now}` → `{numbers}`：她看得到哪几件：没办完的全部，加上一天内结束的最近 3 件（按 `endedAt`，没有时退回 `startedAt`），按编号 |
| `handoff.route` | `{pieces}` → `{route}`：只有一件在等回答时对方下一句就是它的回答（`{to: "answer", work}`），否则由她判断（`{to: "her"}`）；等卡片确认的不算 |
| `handoff.act` | `{handOff, pieces}` → `{act}`：`start`、`answer`（在等回答）、`steer`（在办、刚交出去、等卡片确认）、`continue`（办完了、没办成）、`pickUp`（被打断）、`stop`（没办完的）、`nothing`（叫停的、不存在的） |
| `handoff.labelled` | `{number, asked, othersUnfinished, content}` → `{text}`：有别的件没办完时前面加 `【#N 前 12 字…】` |
| `handoff.her_choice` | `{options, text}` → `{choice}`：她给选择题的回答换成选项序号。只认两种：整个回答只有一个序号（纯 ASCII 数字，不带符号、不带前导零，后面最多跟一个 `.`、`。`、`、`、`)`、`）`，前后只有空白，在选项范围内；各端渠道里对方回的序号也按同一条认），或整个回答去掉句末的句号、感叹号后和某个选项的 `value` 或 `label` 完全相同（不分大小写；问号不去，「东京？」是在问）。这个数字本身作为整数出现在某个选项名里时（`2` 对「2号」「11月2号」「2」，也对全角的「２号」和中文数字「周二」「两张」；`20:00`、「十二月」里没有 `2`，不带十百千的中文数字连写如「一两天」每个字也各算一个）不按序号认，因为它可能就是那个名字；选中项的序号也是这样时，回答那一项的 `value`，不回答序号。其余一律原样留着，由各端重问或交给帮手：从别的写法猜选项会选错，宁可问两次。选项只收 `value`、`label` 两个字段，多余字段 `bad_input`；空的选项名谁也不点 |
| `handoff.next_number` | `{numbers}` → `{number}`：最大的加一，从 1 起；已经到 u32 上限时 `bad_input` |
| `handoff.work_input` | `{instruction, theirWords}` → `{input}`：交给助手的话，附上对方原话（只作参考） |
| `handoff.ended_line` | `{text, failed}` → `{line}`：一件办完时她在对话里说的那句，结果各行去掉引用、标题、列表记号后连成一行截 80 字；`-` 后面跟空白才是列表记号，`-5°C` 的负号留着 |
| `handoff.section` | `{host: "site" \| "mac", lines, waiting, answered?}` → `{section}`：她的说明，`lines` 是 `shown` 各件的 `line` |

- 时间照全库的约定是微秒；规则按整秒算（向下取整）。`piece` 是 `{number, asked, startedAt?, endedAt?, standing}`。
- 输入里有任务原文和对方的话，所以 `bad_input` 和其他调用一样只说缺了或多了哪个字段，或者输入不合形状，不引用输入里的值。
- 她读回的问题、结果、原因都压成一行，超过 200 字截断并加「…」。
- `standing` 是 `{state, …}`：`doing`（`progress` 百分比、`steps` 步数，可缺）、`starting`、`confirming`、`waiting`（`question`）、`cutOff`（`by`: `restart`、`appQuit`）、`done`（`result`）、`failed`（`why`）、`stopped`。站点现在用到 `doing`、`waiting`、`cutOff`、`done`、`stopped`；其余照原生的说法加进来，给经 FFI 的端用。
- 一致性对照在 `crates/conformance/v1/handoff/`，经 C 入口跑；`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-core-ffi handoff` 照 crate 重写 `output`，只随一次写明理由的改动用。

## 她的演出（`motion.*`）

动作导演的判断：问判断模型哪些题、它的答案怎么读、怎么校验、怎么落到各个部位，兜底动作，没人和她说话时她在做的事怎么演。规则在 `myriad_merope::motion`，2026-11-02 从站点后端的 `merope/motion*`、`motion_local.rs`、`standing.rs` 只挪不改地搬来（`questions`、`control`、`way`、`presence`、`floor`、`standing`）。问模型（只答题的模型走它自己的接口，聊天模型走结构化输出）、超时和预算、读人设、记账、发事件、按她在做的事保留一份方向和过一会儿再问，都留在各端。

`moment` 是她此刻的样子：`{phase, mood, activity, userText?, responseText?, previousPhrases?, taskSuccess?, rigState?, motionStyle, turnFace?}`。`phase` 是 `reaction`、`delivery`、`outcome`、`proactive`、`mood`、`presence`（没人和她说话）；`mood` 是 `affect.transition` 的输出；`rigState` 是整份 `RigStateSummary`（不再经 `sanitize_rig_state`）；`motionStyle` 是这一轮定下的动作风格（`round_motion_style`）；`turnFace` 是这一回合已经给她换上的脸（端在这一回合最后发出的指令里 `baseline.face`，回合开始和没发过时不给；只算判断模型为回话出的指令：接话前的反应不算，那张脸回应的是对方的话；回话开头按关键词先发的兜底指令也不算），一个窗口对脸拿不准（答案不够把握或没问）时 `motion.plan`、`motion.way` 留着它，不退回平常的脸，只有拿得准的答案（包括拿得准的 `none`）才换脸；`motion.way` 和题里的「她现在的脸」也都把它当成她现在的脸（端报的 `rigState.face` 可能还没跟上），已经换上的脸不再问路。不给就和以前一样。`moment` 不收没列出的字段，钉在这以前的核心会拒收带 `turnFace` 的 `moment`，所以先钉核心再传它。题目按这一轮的风格套到 `rigState` 上之后的样子出。

| 调用 | 输入 → 输出 |
| --- | --- |
| `motion.asked` | `{moment, persona?, direct}` → `{hidden: false, state, questions}`，或脸没人看得见时 `{hidden: true}`（什么都不问）：`direct` 为真是给只答题的模型的一套（每个部位一题），否则是给聊天模型的较短的一套；`presence` 问站立演出 |
| `motion.chat_prompt` | `{questions}` → `{system, schema}`：同一套题交给聊天模型时的系统提示和答案的 JSON Schema |
| `motion.plan` | `{moment, answers, direct}` → `{plan}`：答案（每题 `{choice, confidence}`、`{noul}` 或 `{score, confidence}`）照导演写计划的样子拼成计划；把握不够（低于 0.3）的不演 |
| `motion.way` | `{moment, answers}` → `{way: {from, to, state, questions} \| null}`：答案换了脸时，再问一句路上经过哪张脸；没换是 `null`。新脸是计划真正换上的那张（`motion.plan` 的 `baseline.face`）：转述别人的感受、或契约里没有的脸名，都回她平常的脸 |
| `motion.lay_way` | `{plan, answers}` → `{plan}`：把那一句的答案（经过的脸，最多两张）放进计划的 `baseline.via` |
| `motion.direction` | `{moment, answer?, fallbackToLocal}` → `{outcome, dropped, directive}`：导演的回答（`motion.plan` 的计划写成文字；没回答、出错或超时就不给）变成她要演的。`outcome` 是 `hidden`、`continued`（导演说接着演，什么都不发，也不重放兜底）、`director`、`floor`（导演没有可用的回答，`fallbackToLocal` 为真时演兜底）、`unplayable`（这张脸演不出）、`none`（没回答又不要兜底：兜底已经在演了）；`dropped` 是回答来了但不是合法的计划 |
| `motion.floor` | `{moment}` → `{directive}`：兜底动作，只看她的状态，不读文字；回合一开始先演 |
| `motion.standing_doing` | `{thing?, lazing?, together}`（`thing`、`lazing` 恰好给一个）→ `{way, activity}`：她在做的事（`sources::Thing`，或闲着的那一种）告诉导演时的说法，和导演联系不上时按哪一类演（`presence::WAYS`）；`together` 是有人和她一起听 |
| `motion.standing_together` | `{what}` → `{activity}`：有人和她一起听时的说法，给只有「她在做什么」那几个字、没有那件东西（`sources::Thing`）的端（`standing::together_on`，`standing_doing` 的 `together` 也用它） |
| `motion.standing_floor` | `{moment, way}` → `{directive}`：导演联系不上时的站立演出，按 `way` 用固定规则演，循环 20 秒 |
| `motion.standing_acting` | `{directive}` → `{acting}`：导演给的站立演出算不算演了什么（有谱或有站姿） |

- **一轮的顺序**（站点 `merope/motion.rs` 的 `direct_motion_inner`）：`motion.floor` 先演；`motion.asked` 拿题，`hidden` 就停；问模型（聊天模型先用 `motion.chat_prompt`）；`motion.plan`；`motion.way` 有题就在剩下的时间里再问一次，答上来用 `motion.lay_way`；`motion.direction` 交出要演的。站立演出另用 `motion.standing_doing` 拼出 `activity`，导演没答出来时用 `motion.standing_floor`，过一会儿再问。
- **一致性对照** `crates/conformance/v1/motion/`：前八个调用的用例是搬家前用站点后端的代码录下来的输入输出，`standing_doing`、`standing_acting` 照后端的规则手写；`myriad-merope` 的 `tests/motion_conformance.rs` 经 crate 跑，`myriad-core-ffi` 经 C 入口再跑一遍。只随一次写明理由的改动改，`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-merope --test motion_conformance` 只重写输出变了的文件。2026-11-02 改过一次：转述别人时 `motion.way` 不再朝计划没换上的脸问路（录下的 `way.json` 里这类用例随之改写）。2026-12-07 又改过一次：聊天模型那条路上头往哪边歪、往哪边别开，改由这一回合不变的 `userText` 和 `mood.revision` 定，不再按越流越长的回复字数的奇偶定（一个回复里随窗口左右来回摆），录下的 `plan.json` 里一个用例的左右随之改写。

## 想说的话（`speech.*`）

她想说的每一句，不论哪一端、哪条路径，都是同一种「想说的话」；该不该说由核心一处判断，从哪说、说到什么程度（出口、仲裁、打断）留在各端；说出去的结果记进「说过的话」账（她日志里的 `speech.said`），所有判断都读这本账。规则在 `myriad_merope::speech`，2026-11-03 按「统一说话」的设计加进来。

想说的话 `wish` 是 `{to, source, seed, seedFrom, thing?, inPerson?, keepsUntil?, called?, needs?, at, text?}`：`to` 是给谁、`seedFrom` 是它的材料在哪听来的（都是 `audience.admits` 的听众形状）；`source` 是 `event`、`greeting`、`reach`、`wander`、`share`、`work_done`、`first_line`、`screen`、`other_ai`、`live_lull`、`game_remark`、`group_interject`、`group_share`、`group_first`（没被叫到），`reply`、`group_at`、`touch`、`game_turn`（被叫到）；`thing` 是这件事的键（同一个键算同一件，什么让它算新的写进键里）；`inPerson` 是只当面；`keepsUntil` 是能等到什么时候（不给就是现在或不说）；`called` 是被叫到；`needs` 是它要做的事要的授予（提议办事不算）；`text` 是写好的台词，写好后再受理一次。账里一行 `Said` 就是 `speech.said` 的载荷加上 `to`（从行的受众和 `subject` 来），只有 `at` 换成微秒；端不用自己拼，`speech.said_from_rows` 把日志行原样转过来。`Said` 读得宽：不认识的字段忽略，不认识的 `source` 读成没有，不认识的 `extent` 算没送到，一行怪的不会让整批失败。

| 调用 | 输入 → 输出 |
| --- | --- |
| `speech.admit` | `{wish, ledger?, granted?, dnd?, theyOpened?, present?, now, lastTalkAt?, theyWroteAt?, doing?, touchedAt?, zone}` → `{outcome: "say"}`、`{outcome: "ask", facts}`、`{outcome: "wait", until}` 或 `{outcome: "refused", why, …}`。被叫到的只过受众和授予，然后 `say`。没被叫到的过四条硬规则：勿扰（`theyOpened` 除外）、受众、授予（`granted` 是授予层，不是声明或批准）、一字不差/同一件（账里对同一受众的上一句、同一受众已说过同一个 `thing`；只算送到了的行）；再过保险丝（同一受众 1 小时内主动 60 句就拒，`why: "fuse"`，各端当错误报）、过期（`stale`）、只当面而对方不在（能等就 `wait`，否则 `notThere`）；其余都是 `ask`，`facts` 是交给她判断的事实（英文，一条一行）：为什么想说、上次聊是多久前、最近主动说过的几句和对方回没回、这件事在别处说过（只给「私聊里」或群名，不给原话）、现在是不是她的夜里、手上在办的事、刚被摸过 |
| `log.partner_wrote` | `{rows, ledger?}` → `{at?}`：伙伴最后一次对她说话的时刻（微秒）：日志里伙伴私聊受众中、作者是主人的 `segment.line` 最晚的时钟，哪一端写的都算，忘掉的不算。各端在 `speech.admit` 之前调，和本端最后一次输入取较晚的当 `theyWroteAt` |
| `speech.said_from_rows` | `{rows: [{audience, subject?, payload}]}` → `{ledger, skipped}`：`speech.said` 的行（受众 `personal:<主人>` 或 `group:<群>`，私聊的 `subject` 不给就是主人，载荷照日志存的样子）转成账；她自己的受众、载荷不成形的行跳过，`skipped` 是它们的下标 |
| `speech.told` | `{ledger, to, thing?, text?, now}` → `{verbatim, sameThingAt?, elsewhere?, unaskedLately}`：账的查询；`elsewhere` 是 `{venue: "private", at}` 或 `{venue: "group", at, group, name?}`，最近的在前 |
| `speech.choice_prompt` | `{soul, lives, atPause?, hands, heldBy?, scene?, pause?, reactions?, now}` → `{system, input}`：几句都在等同一个人时，一次挑一句的提示；`lives` 是她住在哪（`on their Mac`），`hands` 是 `{id, source, line, raisedAt}`，`heldBy` 是 `her_speaking`、`they_speaking`、`they_typing`；输入里的文字先过密钥扫描。从原生 `Arbiter/SpeechChoice.swift` 搬来 |
| `speech.choice_parse` | `{raw, hands}` → `{choice: {say?, letGo} \| null}`：只留等着的那几句的 id（大小写不同的 UUID 算同一个）；超过 64 KiB、不是 JSON、没有 `let_go` 是 `null` |
| `speech.markers` | `{}` → `{markers}`：统一的标记表，每种 `[[…]]` 的名字、写法、意思、是谁的、核心里哪个函数读它、今天哪几端照着做 |
| `speech.reply` | `{reply}`（模型原样的回复）→ `{said, quiet, react, kept}`：她这一轮怎么对待那句话。`quiet` 是看了不回：只有 `[[quiet]]`、别的什么都没有（话、贴纸、办事、音乐都算有）；`react` 是她点在对方那句上的表情（`joining::REACTIONS` 之一），可以单独用也可以和话一起；`said` 是去掉这两个记号后的话，别的记号留给各自的读者；`kept` 是要和她这一轮一起存下的记号，存下了，`chat.history_*` 才会把那一轮原样带给她下一次看。空回复不是她不回，是出错 |
| `speech.strip_markers` | `{text}` → `{text, held}`：去掉所有标记（标记独占的一行一起去掉）、结尾还没写完的标记先扣住不显示 |
| `speech.texts` | `{}` → 保险丝的数和窗口、最近几句给她看几句、挑一句的超时、每句给多少字、答案的 schema |

- **今天的门槛变成事实。** 站点的 15 分钟同类事、180 秒×精力的主动冷却、问候的 12 小时、走神 10 分钟、分享 20 分钟、reach 的 2 小时和睡着不发、在办事不说，原生的同类门槛和 1 分钟触摸，受理都不再拦，而是写进 `facts`。各端换过去要逐条用回放 A/B（分步第 3 步）。
- **一致性对照** `crates/conformance/v1/speech/`：`admit.json` 的每个用例另带 `today`（今天站点和原生的结论、谁定的、在哪），`myriad-merope` 的 `tests/speech_conformance.rs` 核对：硬规则定的，受理也按同一个理由拒；门槛定的，受理放行并给事实。`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-merope --test speech_conformance` 重写 `output`，`myriad-core-ffi` 经 C 入口再跑一遍。

## 走神和值得通知（`memory.wander`、`wander.*`、`notify.kind`）

两条判断只写在这里，站点和原生都调它（2026-11-05 收掉两端各一份的副本）；谁在场、她最近想过什么、把念头交给事件判断，各端自己编排。

| 调用 | 输入 → 输出 |
| --- | --- |
| `memory.wander` | `{rows: [{content, concepts?, at, primed?, thoughtAt?}], now, rolls}` → `{landed: {index, gap?: {name, known}} \| null}`：她的思绪在一个人的记忆上走一段（`recall::wander`）。`rows` 是这个受众听得到的、关于他们的记忆，新的在前；同样的字（`rank::normalize_content`）只算一次，不到两条不走。从 `primed`（还在心上的，取最大的，相同取最后一个）出发，没有就随机挑一条、偏向新的；沿联想走最多 `WANDER_STEPS`（3）步（`association::wander`：共同的概念、同一段时间里学到的），不落在 `thoughtAt` 不到 3 天（`NOT_AGAIN_SECS`）的记忆上。`index` 是落在 `rows` 里的下标，`gap` 是那条里她只知道一点的概念和她有几条（`thinly_known`）。`rolls` 是走的时候依次用的 0..1 均匀数：没有 `primed` 时起点用一个，每步一个，给 4 个；不够是 `bad_input` |
| `wander.quiet` | `{userAt?, proactiveAt?, thoughtAt?, cooldownSeconds, now}` → `{quiet}`：静了够久，她的思绪才飘到他们身上：他们上次说话至少 3 分钟、她上次主动开口至少 `cooldownSeconds`（她自己的冷却，累了更长）、上次走神落定至少 10 分钟 |
| `wander.thought` | `{content, gap?: {name, known}}` → `{text, event}`：念头交给事件判断时的文字，落在只知道一点的事上时带上这件事实；`event` 是 `agent.merope.thought` |
| `notify.kind` | `{kind}` → `{inPerson, needsPresence, taskOutcome, interruptsWhenAway, worthNotifying}`：一个事件键是哪一种。`needsPresence`：只在她在场（页面在、有脸的端脸也在）时才判断；等于 `inPerson`，只有屏幕的一眼（`agent.merope.screen`）例外：她不在场也照样判断、接过来，要说的话仍照当面的规则（2026-11-11 定）。`inPerson`：只当面说、或者不说（走神、自己查到的、自己做了的、在玩的、子端告诉她的四种 `moment`、和主人一起看、直播冷场），永远不是通知、不进日记；`taskOutcome`：任务的结局或等主人回答；`interruptsWhenAway`：值得在人不在时打扰（任务结局、`phantasi.source_error`、`platform.sync.failed`、`agent.merope.platform_activity`、`report_ready`、`reach_out`）；`worthNotifying`：人没在看时要不要通知：不是摸她、不是只当面的，并且值得打扰或是她自己的（`agent.merope.` 开头）。站点的通知目录（每个键、偏好开关）还在站点，哪些键值得打扰从这里读 |

- **一致性对照** `crates/conformance/v1/wander/`（`memory.wander` 的前 40 个用例和 `wander.quiet`、`wander.thought` 的录制用例是原生照站点录下的参照，两端今天都过）和 `v1/notify/notify.kind.json`（每个用例另带 `today`：站点和原生今天的结论；两端一致的，核心说的一样，`myriad-core-ffi` 的测试核对）。`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-core-ffi wander` 只随一次写明理由的改动用。

### 记忆回想排序（`memory.rank_marked`）

| 调用 | 输入 → 输出 |
| --- | --- |
| `memory.rank_marked` | `{rows: [{id, content, concepts?, source, createdAt, accessCount, lastAccessedAt?}], query?, limit, priming?, breadth?, byMeaning?, now}` → `{chosen: [{index, broughtToMind}], nextPriming, filler}`：与站点共用的记忆回想排序（`myriad_agent_rules::memory::rank::rank_marked`）。`rows` 按最新在前传入；返回的 `index` 与 `filler` 均指向传入 `rows` 的原始下标（空白与重复正文已去重），`nextPriming` 为下一轮留在心上的记忆激活度映射 |
| `memory.as_read` | `{rows: [{content, cues}]}` → `{texts}`：`myriad_merope::cues::as_read`：回想按字面和意思读一条记忆时读的那段文字（也是给它算向量的那段）：先是它说的，再一行一句什么时候会想起它（`cues::clean`：每句压成一行、最多 `CHARS` 60 个字、去重、最多 `KEPT` 3 句）；给回去的仍只是它说的。原在站点 `memory/unified/cues.rs` |
| `memory.merge_when` | `{here, there}` → `{when}`：`myriad_merope::cues::merge`：同一条记忆两端各有的线索合成一份，不超过 3 句时谁也不丢。两边先各自 `cues::clean`，合起来去重；不超过 `KEPT`（3 句）就全留，超过时按每句的 sha256 从小到大取前 3 句。和谁问、谁后写、合几次都没有关系：两端怎么换着合，最后都是同样几句。`memory.ends_take_in` 里已经合好；两端都换过去以后这个调用没有人用，下一轮删。一边为空或两边一样时原样、不改顺序。出错不复述收到的值 |
| `memory.standing_out` | `{closeness: {id: f64}}` → `{standing: {id: f64}}`：`myriad_agent_rules::memory::rank::standing_out`：每条记忆按意思比其余的突出多少（`(closeness - 平均) / 标准差`），只留至少 `STANDS_OUT` 的；不到 `AT_LEAST` 条时一条也不算突出 |
| `memory.cosine` | `{left, right: [..]}` → `{cosine: [f64]}`：`myriad_agent_rules::memory::rank::cosine`：`left` 和 `right` 里每个向量夹角的余弦，和 `right` 一一对应；长度不同、有一边是空的或全零时是 0，里面有非数（NaN、无穷）时也是 0（JSON 写不出非数）。向量不是 JSON 数字数组：每个 `f32` 四个字节、低位在前（两端存库的就是这种字节），整段 base64；不是 base64 或字节数不是 4 的倍数算输入错。一轮要拿问的话和她记得的每一条比，一次问完（2026-12-14 起给出口） |
| `memory.meaning_limits` | `{}` → `{askWithinSeconds, fillPerAsk, fillBehindWithinSeconds, fillPieceByKind, fillEveryPieces, failedAloneInARow, atLeast, standsOut}`：`myriad_agent_rules::memory::meaning` 的 `ASK_WITHIN`（问题的向量等多久，过了就只按字面）、`FILL_PER_ASK`（一次补多少条缺向量的记忆）、`FILL_BEHIND_WITHIN`（回复之后补的那一批等多久）、`FILL_PIECE_BY_KIND`（按问题／记忆分开问的模型一个请求几条）、`FILL_EVERY_PIECES`（每小时给全部记忆补向量时一轮最多几个请求）、`FAILED_ALONE_IN_A_ROW`（那一轮里一条一条试、连着几条都没补上就当模型没在答）。各端补向量都在回复之后，回想不等记忆的向量；以及 `rank::AT_LEAST`（至少几条记忆才比较谁按意思突出）和 `STANDS_OUT`（突出多少才算）|
| `memory.meaning_for` | `{model, missing}` → `{byKind, askedAs, keptAs, piece}`：`meaning::by_kind`（`mneme-` 开头的模型，即 Mneme Embedding，按问题／记忆分开问）、`asked_as`（问题用 `<model>#q`、记忆用 `<model>#d`，别的模型都用原名；向量都记在原名下）、`piece_for`（`missing` 条缺向量的记忆一个请求送几条：按种类问的是 `FILL_PIECE_BY_KIND`，别的一次全送） |

### 心上还在的（`memory.priming`）

一轮回想剩下的活跃（`memory.rank_marked` 的 `nextPriming`）交给同一段对话的下一轮。这是注意力，不是记忆：各端只按对话存在进程内存里，存在哪、怎么存是各端的；核心只给存多久、同时存几段的规则（站点 `merope/priming.rs` 的规则原样搬来，2026-12-14）。

| 调用 | 输入 → 输出 |
| --- | --- |
| `memory.priming` | `{held: [{scope, keptAt}], now, keep?: {scope, empty}}` → `{warm, drop, keep}`：`held` 是端上现在存着的每段对话（`scope` 是端自己的键）和存下的时刻，`keptAt`、`now` 都是 Unix 微秒。`warm` 是 `held` 里到 `now` 还在心上的那些 `scope`：存下不到 30 分钟（`priming::warm`，`IDLE`；`keptAt` 晚于 `now` 的算刚存）。给了 `keep`（`scope` 这一轮回想完，`empty` 是什么都没剩下）时按 `priming::keeping` 算：`empty` 为真，`drop` 是这段对话自己的、`keep` 为假；否则 `drop` 是所有已经过了 30 分钟的，还在心上的满 `MAX_HELD`（10000）段而这段不在其中时再加上最旧的一段（一样旧取先给的），`keep` 为真，即这一轮的从 `now` 起存下。不给 `keep` 时 `drop` 为空、`keep` 为假 |

### 一条记忆在两端和日志之间（`memory.ends_*`）

同一条记忆，网站和每台电脑各存一份，她的日志里是它的每一行。收取（日志里别端写了什么，这边该变成什么样）和比对（这边有什么日志里没有，该写哪几行）的规则只在 `myriad_memory::ends`（2026-12-21 起；之前两端各写一份，情形对不上）。宿主只做四件事：读行和正文、读本地那一条、照回答写库、存状态。**这一组的时间一律是 Unix 毫秒**，和日志载荷一样，不是别的调用的微秒。

规则（只看日志里的行、本地这一条和上次存的状态，不看谁先到）：

- **没正文的 `memory.write` 当它不存在**，正文到了再看。没正文的 `memory.retire`、`memory.restore` 算数（种类就说明了），原因先按 `faded`，正文到了换。
- **正文和种类**：所有版本里改字时刻最晚的；时刻相同的取日志里靠后的（每一行按它自己的位置；这一端还没写出去的改动算最后），再按节点名。字一样时，一端自己更晚的改动时刻留在本地；别的字要盖过它时，这一端留住自己的，并在下一次比对时写出去。不再比对的一端不会写；整份合并对同样的字取较早的时刻。已知限制：钟差大到改字时刻要截到行的时钟、又正好同一毫秒时，没看到新字的一端只为补依据或线索把旧话再写一遍，这一行在日志里靠后，会盖过那次新字；各端读日志得到的结果仍然一样。日志里一行的时刻是 `wordsAt`（没有就是行的时钟），不晚于行的时钟；本地的字和日志里某一行一样时就是那一行，不一样是这边自己改的（`wordsAt`，没有就用 `changedAt`，不晚于 `now` 和这条在日志里各行最晚的钟里大的那个：接着写的行也不会比它们早）。所以只为补线索重写的旧话盖不掉新话。写出去了却还是日志里那版更晚的（这边的钟慢、又没照下面的宿主规则盖时刻），比对回的 `state.mark` 是空的，下次收取换成日志里那版。找回的词（`cues`）跟着正文：说同样话的各行里最新一条有词的。
- **线索**（`when`）：本地的和每一端最新一行的合起来。
- **依据、引用、发生日**：三栏各自算，收取和比对用同一个判断，谁先谁后都对。本地是空的，或者和某一行 `memory.write` 说过的一样（不管哪一端、哪一版），就用最新一行有它的，比对时不再写，旧的盖不掉新的；哪一行都没说过，就是这边改了还没说出去的：收取时留着，比对时写出去。这条有 `memory.write` 被忘掉过时，没说过的不留（可能就是被忘掉的内容）。出不了端的依据（带本机路径、密钥）留在本地，不写，也不为它重写行。超过 4000 字的先照 `memory.bounded_evidence` 截短再比、再写，这一端留着原来那份。要写出去的依据整段先查能不能出端，截短后再查一次，两次都过才带：密钥正好跨在截断处时，截下的半截认不出来，整段才认得出。改回以前说过的某一版不算改：不写出去，比对回 `rows` 为空、`mark` 为空的 `write`（要照存状态），下次收取换成最新的。
- **在用还是退役**：最后一条 retire / restore 说的，没有就在用；`memory.write` 不改它。退役着又改了字，只写 `memory.write`：在用还是退役只看 retire / restore，再写一条 retire 会盖掉别端刚说的 restore（日志里根本没有这样的行、状态却说退役过的，才补一条）。这依赖一个前提：旧端把 write 读成恢复在用，但比对写出的 `memory.write` 一定带 `wordsAt`，要核心 ABI 8，到不了它们；所以两端要和这组调用同一版上线，上线后不能退回自己写规则的版本。这边改了还没说出去的（和 `state.digest` 的前缀不一致）留着，下次比对写出去；说过退役之后只换了原因的不算没说出去，以日志的原因为准；原因相同而日志那条没写 `by`（写的那端当时没有那条）的，这一端的 `by` 留着，日志写了别的名字才跟日志；只限还是同一次退役：日志最后那条 retire 的 `at` 和这一端的不同，而且这一端那次退役之后有过 restore 的（按 restore 行的钟不早于这一端的 `at`，或者按日志次序，这一端的 `at` 是最后一次 restore 之前某条 retire 写的——各端盖 `at` 的钟可能比日志的钟快），整条跟日志（留着旧名字，以后忘掉那个名字时会把这条误删）。没有 `state`（或者是后面没跟着日志那一版的 `skipped:…`）的：日志里有过 retire / restore 就跟日志；一条都没有过、本地是退役的，退役留着，下次比对写出去。先比对也一样：日志里有过 retire / restore 的，比对不写 retire 也不写 restore，状态照本地记（`in_use(本地是否退役, 字)`）、`mark` 置空、回 `lookAgain`，由收取按日志定；直接存成日志的样子，下次会被当成这边改了没说。这一端从没有过的，日志里退役了也带来，按退役落（原因、`by` 照日志，正文没到的原因先按 `faded`），状态前缀 `retired:`：取代它的那条指着它，两端的「忘掉」顺着 `supersededBy` 往回找，断在哪里，前面的就留在库里和日志里。这一端有过、清掉以后状态是 `retired:` 的不带回来。
- **谁说的、从哪学来的**：已有的一条留自己的。最早那一行是别端写的又没说是谁说的，这边存的只是猜的：永远不写出去，日志里后来说明了就换成说明的。
- **忘掉**：每一行都被忘掉，记忆跟着走（这一端自己忘掉后又用同一个编号新做的一条除外，比如网站的 `day_<日期>`）；收取之前就比对的，有状态、或者本地的字没说改字时刻、或者改字不晚于被忘的那一行，也不把它写回去。只有某几行被忘掉而本地的字不在剩下的行里、又不是那之后改的时，本地那版不算（它可能就是被忘掉的字），也不再写回日志。忘掉后用同一个编号重写的一条到不了别端（忘掉一个对象管它以后的每一行），在这一端也可能再被忘掉：还没有解决。

| 调用 | 输入 → 输出 |
| --- | --- |
| `memory.ends_seen` | `{here, rows: [{id, origin, kind, forgotten?, bodied}]}` → `{seen}`：预筛，不用正文。`rows` 是这条记忆在日志里的全部行，`bodied` 是正文在不在这一端（不必解开），要和传给 `ends_take_in` 的 `body` 有没有是同一个意思；做不到时（正文在但解不开）这一条每批都会重看一次，结果不会错。本地有这条、并且 `seen` 和存着的 `mark` 第二段一样，就没有要收的，不必取正文。只算别端的行（和正文在不在）和被忘掉的 `memory.write`，本端自己写了行不会变 |
| `memory.ends_take_in` | `{here, rows, local?, state?, follows, forgottenHere?, sources, now}` → 收取，见下 |
| `memory.ends_compare` | `{here, local?, state?, rows?, replaces?, createdAt, now, legacyDigest?}` → 比对，见下；只有拿着执笔权的一端调它 |

- `rows` 的每一行：`{id, hlc, origin, dseq?, kind, forgotten?, body?}`，任何次序，重复的按 `id` 算一次；`body` 是载荷，没到就不给。
- `local`：`{text, kind, cues?, when?, evidence?, refs?, happened?, retired?, wordsAt?, changedAt, speaker?, source?, wordsStay?}`。这端没有这条就不给。`evidence` 是随日志走的那一份；`retired` 是 `{at, why, by?}`，`by` 是 `memory:<id>`；`changedAt` 是这端上次动它的时刻；`speaker` 是 `her`、`partner` 或不给；`source` 是出得去的那个词，这端自己给别端来的记忆用的词（站点 `sync`）不给；`wordsStay` 是「请她别记」的那一类，什么都不写出去。
- `local.evidence` 给之前，先把里面这一端自己的编号换成日志里的编号；**不要**先问 `memory.evidence_may_leave` 滤掉：滤成空的会被当成本地没有，收取时那份就被清掉了。能不能出去由核心判。
- `state`：`{digest, mark?}`，照回答原样存、原样给。`digest` 是 `memory:…`、`retired:…`、`skipped:…`；日志里已经有这条的别的字时，`skipped:…` 后面还跟着 `|memory:…` 或 `|retired:…`，说日志里有的是哪一版、在不在用；已知限制：2026-12-26 以前存下的 `skipped:<字>` 没有后面这一段，也看不出日志里有没有那版，照旧当作没有，直到这边再改字或者别端又写了它；`mark` 是 `3|<seen>|<back>`，别的样子是以前存的，当作没看过。不是照 `keep` 写、也不是在这一端编辑出来的整份写入（整份合并、导入、从别处整条拷来覆盖），写完把它的 `mark` 清空、`digest` 留着：带来的那份可能缺这一端自己的行里说过的依据，下次收取要重看一遍。
- **宿主盖改字时刻**：在这一端改了正文或种类，`wordsAt` 写 `max(校正过的现在, 这条原来的 wordsAt + 1 毫秒)`，原来没有就写校正过的现在。这样改的是看见过的那版字，不管这一端的钟慢多少，都排在它后面：截到日志最晚的钟以后时刻相同，还没写出去的改动排在日志里每一行后面，写出去的行在日志里也在后面。
- `follows`：在这一端清掉一条，是不是只清了自己的那份副本（子机）。真：那条还在用，下次收取会带回来一次。假：这里没有了就是真没有了，不带回来，由比对写 `deleted` 的退役。网站恒为假。`forgottenHere`：这一端已经忘掉过它：自己忘的，或者照 `forget` 的回答忘的（回答是 `forget` 时要记下来）；只是日志里听说了、还没收取的不算。`sources`：这些行的 `source` 里，这一端认识、会照原样存的词；不在里面的不会给回来（端自己记成「别的端记下的」）。
- `ends_take_in` 的回答按 `do` 分：`nothing`（什么都不写）；`mark` `{state, wordsAt}`（存状态；`wordsAt` 不空时把它存进本地没有改字时刻的那一条，只存这一栏，不推「上次动它」的时刻，摘要不变）；`forget`（照这一端「忘掉」的做法连带清）；`keep` `{memory, new, wordsFrom, wordsChanged, dropDerived, speaker, source, origin, at, state}`。`memory` 是 `{text, kind, cues, when, evidence, refs, happened, retired, wordsAt}`，每一栏都是该写成的样子，空就是清掉，端不再合并。`wordsFrom` 是 `here` 时正文、种类和找回的词是这端自己的，不用动（端存的词带别名，写一遍会丢）；`there` 时照 `memory` 写。`wordsChanged` 只管推「上次动它」的时刻；向量是正文**或线索**（`when`）变了都要重做。`dropDerived` 时把由旧字做出来的都清掉。`speaker`：新的一条是日志说的（空就由端按自己的缺省存；`origin` 是这一端自己时不许猜，存成没写，不然猜的会写出去）；已有的一条只在要改正猜的时候给，给了就写。`source`、`origin`（最早写它的端）、`at`（创建时刻）只在 `new` 时有。**宿主要做的一步**：`new` 且 `memory.retired.by` 不空时，落库前沿 `by` 往下走，两端一样，每一步按这个次序：① 那条在这一端 → 停，照写；② 那条在这一端忘过，或者它在日志里有行而且全都忘掉了 → 算忘过；③ 看它在日志里最后一条没忘掉的 retire / restore：是 restore、没有、或者 retire 没写 `by` → 停，照写；是写了 `by` 的 retire → 取那个 `by` 接着走。最多 64 步，绕回走过的就停，照写。走到忘过的，这一条按 `forgottenHere: true` 重问（回 `nothing`，不落库），并在本地给它留一个静默的「忘过」记号（不写 `forget` 行，不告诉别端），以后再来直接按忘过问，不再走这一趟。不然取代它的那条已经忘了，它却作为退役的旧版回到库里。
- `ends_compare` 的回答按 `do` 分：`nothing`；`needRows`（带上 `rows` 再问一次；日志里有的就是这边的字、只变在用和退役时不会要）；`write` `{rows: [{kind, payload}], state, wordsAt}`，照次序写行、存状态，`wordsAt` 不空就只存这一栏，不推「上次动它」的时刻，`rows` 可以是空的（只换状态）；带着 `lookAgain: true` 的（不需要时不出这一栏），照写以后马上对这条收取一次，不等下一批：写出去的字敌不过日志里那版、本地某一栏是日志旧的那版、没有状态而日志说过在用与否，这三种都是日志里的盖过这边的。收取把日志的那版换进来，再比对就不会再要，所以不会来回；`skip` `{state}`（这条 `memory.write` 日志不收，不写，本地再变才重看）。日志里已经有这条的别的字时，不收的只是新的字：这一端又退役或恢复了它，照样回 `write`，`rows` 里只有 `memory.retire` 或 `memory.restore`；这一端删掉了它，照样回 `deleted` 的退役。会不收的要宿主先规整好：正文空的、`cues` 里有空词、`source` 不是 32 字以内的小写字母数字下划线、`refs` 里有不是原话那类编号的或超过 64 个（一个不合格，整组都不写）、`happened` 不合格式、`replaces` 里有不是 `memory:<id>` 的。退役的原因和 `by` 不合格不会这样：原因截到 16 字、空的写 `faded`，`by` 去掉。端里没有了、状态却是 `memory:…`（或者 `skipped:…|memory:…`）的对象也要问一次（不给 `local`），回的是 `deleted` 的退役。
- `legacyDigest`：以前自己算摘要的端（Mac）给它自己旧算法现在算出来的那一个，和存着的一样就只换成新的样子，不重写行。站点不给：核心的算法就是它原来那一个。

不拿执笔权的一端改了什么，等它拿到时才写出去；这期间它改的都不会被别端的回写盖掉。两边都改过正文时留晚的那一版，早的没有说出去过就没有了；两边都改过依据、引用或发生日时，留后说出去的那一个。

### 一条记忆是什么、来源总表、超限淡出（`memory.record_*`、`memory.clean_concepts`、`memory.bounded_evidence`、`memory.evidence_may_leave`、`memory.sources`、`memory.fade_excess`）

一条记忆的种类、各部分留多少、要存下的东西怎么清理，哪些来源单独存放、哪些只管拦住、哪些事后补概念，每人超过上限时先淡出哪些：只在 `myriad_memory` 写一份（`record`、`sources`、`fade`，站点 `memory/unified.rs`、`unified/evidence.rs` 原样搬来，2026-12-14）。调用在 `calls/record.rs`。行存在哪、同样的话是不是已经有了、读哪些行、把点到的行停用，都留在各端。键名 camelCase；时间是 Unix 微秒；字数按 Unicode 标量（Rust 的 `char`）数。进来的是人说的话，输入不合时的报错不带任何值。

| 调用 | 输入 → 输出 |
| --- | --- |
| `memory.record_limits` | `{}` → `{maxActive, contentChars, concepts, aliases, conceptChars, evidenceChars, reasonChars, importanceUnsaid, kinds, aboutPerson, forWork, shortNote}`：`record` 的 `MAX_ACTIVE`（每人活跃 1000 条）、`MAX_CONTENT_CHARS`（正文 400 字）、`MAX_CONCEPTS`（5 个概念）、`MAX_ALIASES`（每个 5 个别名）、`MAX_CONCEPT_CHARS`（每个名字 24 字）、`MAX_EVIDENCE_CHARS`（证据 4000 字）、`MAX_REASON_CHARS`（停用原因 16 字）、`IMPORTANCE_UNSAID`（没给重要程度时 0.5）；`kinds` 是 `Kind::ALL` 七种的词（`fact`、`preference`、`lesson`、`pattern`、`narrative`、`knowledge`、`done`），`aboutPerson` 是 `ABOUT_PERSON`（对方说的关于自己的），`forWork` 是 `FOR_WORK`（办事怎么做）；`shortNote` 是短期记录的来源词 `chat_note` |
| `memory.record_check` | `{kind, content, concepts?: [{name, aliases?}], importance?, evidence?}` → `{record: {kind, content, concepts, importance, evidence} \| null, refused: "empty" \| "unknown_kind" \| null}`：`record::check`，一条要存下的记忆存成什么样。`content` 空白压成一个空格、截到 `contentChars`（`normalize_content`，和回想去重用的是同一个）；`concepts` 照 `memory.clean_concepts`；`importance` 夹到 0–1，不给（端上不是数的也不给）是 `importanceUnsaid`；`evidence` 照 `memory.bounded_evidence`，不给是 `null`。正文什么都不剩是 `refused: "empty"`（没东西可存，不是错），先于种类判断；`kind` 不是七种之一是 `"unknown_kind"` |
| `memory.clean_concepts` | `{concepts: [{name, aliases?}]}` → `{concepts}`：`record::clean_concepts`。名字和别名各压空白、截 `conceptChars`；少于两个字母数字且没有非 ASCII 字母数字的丢掉；名字按小写去重，别名去掉和名字相同的、彼此相同的，最多 `aliases` 个；最多留 `concepts` 个，顺序不变 |
| `memory.evidence_may_leave` | `{evidence}` → `{ok}`：这段证据能不能随记忆出端（`myriad_nodes::evidence::may_leave`，规则见日志载荷表 `memory.write` 一行）。自己拼 `memory.write` 的宿主写之前先问，`ok: false` 就不带证据写；经 `memory.ends_*` 的不要先问，由核心判；出错不复述收到的值 |
| `memory.bounded_evidence` | `{evidence}` → `{evidence}`：`record::bounded_evidence`。不超过 `evidenceChars` 的原样；超过时，是 JSON 对象的依次去掉最大的字段（`key`、`thing` 不去，一样大去键名靠后的）直到放得下，给回的是重新写出的对象（键按字母序）；别的直接截断 |
| `memory.sources` | `{}` → `{sources: [{source, kept, concepts}], keptApart, ownSaid, holdsBack}`：`sources::TABLE`，来源总表里不是普通来源的那些，不在表里的都是普通来源（和别的一起回想、补概念）。`kept` 是这种行怎么读：`apart`（单独存放，各有各的读法，不进普通回想：`keptApart` 那 12 种）、`ownSaid`（她在私聊里说的关于自己的，`self_said`：挂在听的人名下，但只当她自己说过的话读）、`holdsBack`（只管拦住，不是事实：`asked`、`left_alone`，就是 `not_to_keep.sources` 的两个）。`concepts` 是这种行写下时没有概念的话事后补不补：只有 `ownSaid` 补。`keptApart`、`ownSaid`、`holdsBack` 是按 `kept` 分好的三列，顺序固定。表现在只有这两栏；能不能同步、多久淡出、算谁说的、挂到节点哪里还在各端 |
| `memory.fade_excess` | `{rows: [{id, source, origin?, importance?, createdAt, accessCount, lastAccessedAt?}], now, onlyOrigin?, shortNotes}` → `{fade: [id]}`：`fade::excess`，一个人的活跃记忆超过 `maxActive` 时淡出哪些，先淡的在前。算数的行：来源不是 `holdsBack` 的；给了 `onlyOrigin` 时只算 `origin` 等于它的（站点给 `site`：别的端写的由那一端自己放掉；不给就不看 `origin`）。算数的行不超过上限时是 `[]`；超过时按重要程度从低到高、一样的按现在想起它有多容易（`strength::of_row`；`shortNotes` 为真时来源是 `shortNote` 的行用 `short_of_row`，几天就淡，站点为真）从低到高排，取超出的那几条；两样都一样的保持传入的顺序。`importance` 不给的行按没说过重要程度的算（`IMPORTANCE_UNSAID`，0.5；端上不是数的就不给），这样任何一批行都只有一种先后（2026-12-20 前是和谁比都算一样重要，先后可能自相矛盾）。端只传自己本来就会读的那批行（站点在查询里已经筛过 `origin` 和来源），核心再筛一次结果不变 |

- **两端今天不一样的两处做成了入参**：`onlyOrigin`（站点只淡自己写的，Mac 不看是谁写的）和 `shortNotes`（站点的短期记录淡得快，Mac 没有短期记录这种读法）。补概念带不带 `ownSaid`：表里是带（站点现在的行为，`sources::given_concepts(source, true)`），Mac 现在不带（`given_concepts(source, false)`），由端自己按表筛。

## 这一轮带什么（`recall.*`）

回话之前，她的节点里哪些东西到她眼前：挑哪几个节点、每个带哪几条、节点上「现在」的和已经结束的各一行、「关于你」、每次都带的「他现在的生活」、听说的、要全部翻一遍时由代码列的清单，以及和这一轮条目回想去重。规则在 `myriad_memory::recall`（2026-12-14 由站点 `merope/memory_nodes/recall.rs`、`since.rs`、`shown.rs` 的纯逻辑和 `merope/remembering.rs` 合并几条线索之后那一段原样搬来），站点直接链接，别的端经 `calls/recall.rs`。挑节点本身仍是 `myriad_nodes::recall::pick`（`nodes.pick`），清单仍是 `myriad_nodes::listing`。

端自己做、核心看不到的：按受众读哪些节点和记忆行、哪些来源单独存放（`held[].apart`）、哪些行还被记着、条目回想怎么排（`memory.rank_marked` 之前的取候选）。这些两端取得不一样，`compose` 的结果就不一样，对照测试看不到，要另做宿主对照。一条记忆行写成一行字（`rows[].line`、`recalled.named` 的每一行）2026-12-15 起在核心：`myriad_memory::recall::known::as_known`，站点 `store::as_known_in` 直接调它，别的端经 `memory.as_known`；写出来是空串的那一行端不说：不进回想的结果、不进提示；但 `rows` 里要照样放（`line` 是空串），`compose` 见到空串就不说这条。不放进 `rows`，`compose` 当这条记忆端没给，会退回去用节点条目上的原文，那是没清理过的。

| 调用 | 输入 → 输出 |
| --- | --- |
| `recall.budget` | `{}` → `{picked, entries, aboutThem, together, resident, residentChars, residentSuffixChars, standing, heard, ended, listed}`：`myriad_nodes::recall::Budget::default()`（挑 3 个节点、每个 3 条、「关于你」5 条、全部翻一遍时一共再加 24 条、「他现在的生活」最多 24 项共 600 个字符、每个挑中的节点「现在」最多 8 项），`heard` 是听说的最多几条（`recall::HEARD`，2），`ended` 是一个节点上说几件已经结束的（`since::MOST_ENDED`，2），`listed` 是清单最多几条（`listing::LIMIT`，80）。字数都按 Unicode 标量数。`compose` 不给 `budget`、`heardMost` 时就用这些 |
| `recall.gather` | `{first: {named, broughtToMind?, recent?, ids?, said?}, cues: [{named, recent?, ids?, said?}], thorough, limit}` → `{named, broughtToMind, recent, ids, said}`：`recall::gather`。`first` 是按对方原话回想到的，`cues` 是每条线索各回想到的（端各跑一遍自己的回想）；`named` 是行，`recent` 是其中只是凑数的，`ids` 是 `[行, 记忆 id]` 对，`said` 是按行给的对方原话。先照 `remembering.share` 分（`limit` 已按要不要全部翻一遍定好，`first.broughtToMind` 的条数从名额里扣），再只留选中行背后的 `ids`；不是全部翻一遍时 `said` 只留选中的行，全部翻一遍时全留（节点补上的行可能用得到） |
| `recall.compose` | `{shown, rows?, own?, private, recalled, asked?, now, zone, budget?, heardMost?, query?}` → `{named, heard, listed, picked, resident, notAllHere, went}`：`recall::compose`，见下 |
| `memory.as_known` | `{content, source, speaker, evidence?, at, now, zone}` → `{text}`：一条记忆行写成给她看的一行（`recall::known::as_known`，原在站点 `merope/store/memory.rs` 的 `as_known_in`）。`at` 是她知道这件事的时刻（微秒），`now` 是这一轮的现在（微秒），`zone` 是她的时区（IANA 名或 `±HH:MM`）：日子按 `zone` 换算，和 `now` 在那里同一年时写 `[MM-dd]`，否则 `[yyyy-MM-dd]`。内容先过 `diary.compact_summary`（压空白；以 `{`、`[` 开头的整条清空；去掉带 `api_key=`、`access_token=`、`refresh_token=`、`secret=`、`password=` 的词和 `bearer` 及其后一个词；网址截掉查询串；截到 240 字），压完为空时 `text` 是空串，端不说这一条（交给 `recall.compose` 的 `rows` 里照样放空串，见上）。来路：`chat` 或 `chat_note`（`memory.record_limits` 的 `shortNote`）且 `speaker` 为 `user` 不加括注；`chat` 且 `agent`：证据含 `"letGo"` 是 `(it happened between you)`，含 `"who"` 是 `(you noted this in a group, before you knew them here)`；`said` 是 `(what you told them)`；`event`、`work`、`presence`、`game` 各有一句；其余都是 `(older)`。群里「这是关于别人的」那一句不在这里（`recall.compose` 用 `rows[].about` 加，原生另加自己的）。输入是人说的话，拒收时不引用任何值 |

`recall.compose` 的输入：

- `shown`：这个受众能给她看的（`myriad_memory::shown::Shown`）。`nodes` 每个是 `{id, kind?, name?, aliases?, status?, gone?, head, facts, heard?, latest?}`：`head` 是 `nodes.fold` 折出来的头（读它的 `entries[].refs`、`standing`）；`facts` 是算数的条目、`heard` 是听说的（按可信三档分好，`myriad_memory::shown::sort_entries` 是站点用的那份，没有 FFI 出口，别的端用 `nodes.trust_tier` 自己分）；条目是 `{id, row, memory?, text, saidBy?, at, happened?, state?, open?}`，`id` 是它对应的记忆行 id、没有就是自己的行 id。`held` 按记忆 id 给还被记着的行 `{learned, apart?}`（`learned` 是她知道这件事的那天，微秒；`apart` 是不是单独存放的来源，是的话不算普通条目）。`learned` 按 id 给头里提到的每条记忆是哪天知道的（被取代的也给，微秒）；`takenBack`、`replaced` 是被收回的、被后来的事实取代的 id。`stood`（`[{node, item, text}]`）是已结束的「现在」原来的那句话；`grounds`、`kept`（`[{node, item, memories}]`）是每一项历来依据过的记忆、和后来看到它仍然成立的记忆。`stood`、`grounds` 由 `node.standing` 行算（`myriad_memory::shown::versions`，站点用，没有 FFI 出口）。
- `rows`：按记忆 id，没被排到的条目要显示时用的那一行 `{line, quote?, about?}`。`line` 是端自己把这行记忆写成的一行字（带日期和来路），`quote` 是对方原话（只在它比事实多说了点什么时给），`about` 只在群里、这条是别人的事时给那个人在群里的名字（核心在后面加一句「这是关于某某的」）。
- `own`：`{about?, her?}`，「关于你」和她自己那个节点的 id，这两个不参加挑选。`private`：是不是私聊；群里不带「他现在的生活」。
- `recalled`：这一轮条目回想的结果，形状同 `recall.gather` 的输出。`asked`：回想判断里的 `{thorough?, range?, open?}`（`remembering.read` 读出来的那三项）。
- `now`（微秒）、`zone`（IANA 名或 `±HH:MM`）：她的今天和年份从这里算，核心不读钟。`query`：对方原话，节点的名字或别名被说到时即使没排到条目也会挑中。

输出：`named` 是她知道的事实，一行一条（节点下的带 `节点名: ` 前缀；先是「现在」，再是已结束的，再是条目；然后是不在任何节点上的，最后是「关于你」的）；`broughtToMind` 里已经有的行和重复的行不再出现。`heard` 是听说的。`listed` 是全部翻一遍时代码列的清单（没有是 `null`）。`picked` 是挑中的节点 id（给端查别的东西用，不进提示）。`resident` 是「他现在的生活」，每项 `节点名, since 哪天：内容`，只在私聊。`notAllHere` 是 `[{name, given, of}]`：全部翻一遍时哪些节点没列全。`went` 只在私聊有，是「他现在的生活」带了几项、几项没带上的计数 `{shown, unread, leftOut, hostLeftOut, cut}`（端自己记日志用）；核心不接受挑节点的输入时（id 不合规矩）回 `named` 等于 `recalled.named`、别的都空、`went` 是 `null`。

- 这些行怎么放进提示（哪一节、和条目回想那一节怎么并）还在各端；站点是 `speaking_context/sections.rs` 的 `from_her_nodes`。

## 屏幕上的一眼成为她的什么（`screen.*`）

一眼屏幕（`agent.merope.screen` 的 moment，原生在本机看到的或者子机告诉主机的）接不接过来，由她在本来就要做的决定里自己说。下面三条只管：她的话里哪些能留下、给她看哪些笔记、只知道的那条事实怎么写。两端都调这里（2026-11-10 起；原生跟钉以后改用它，站点做主机时直接用），不各写一份。规则在 `myriad_merope::screen`。

| 调用 | 输入 → 输出 |
| --- | --- |
| `screen.unquoted` | `{tookIn, mood?, note?, shown?}` → `{tookIn, mood, note}`：她接过来的话和心情里，凡是和 `shown`（随这一眼给她看的窗口文字）连续重合够一段的，换成一个 `…`。一段按字宽算：宽字（中日韩、假名、谚文、全角）算 2，其余算 1，够 16 就是一段；比对时空格和换行不算，大小写、全半角不分。替换后她自己的字母和数字不到 2 个，就当她只是知道：三项都是 null |
| `screen.notes` | `{app, thing?, notes: [{kind, title, name?, summary?, aliases?, threads?, active?, updatedAt?}]}` → `{notes: [{label, index}]}`：给她看的笔记。`notes` 是伙伴本人私聊受众里还在的节点（并进别处的由调用方先去掉）；`person` 不给。按回忆用的词法打分（`lexical::score_all`），只留共有完整词的；排序是在用的在前，再按分数，再按最近改过；最多 6 个。`label` 依次是 `n1`、`n2`……，`index` 是输入里的位置，id 不给她 |
| `screen.fact` | `{app, thing?, at, zone, language}` → `{text, source}`：只知道的那一眼写成一条事实：时间（`zone` 里的 `yyyy-MM-dd HH:mm`）、应用、窗口或文件，按 `language` 写日文、英文，其余写中文；没有她的话，也没有页面上的字。`source` 是 `screen` |

- **一致性对照** `crates/conformance/v1/screen/`（输出由核心写下，`myriad-core-ffi` 的测试核对；原生改用前在自己那边对一遍）。`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-core-ffi screen` 在有意改动后重写输出。

## 聊天软件里的她（`speaking.chat_app_section`、`talk_shape.*`、`channel.as_messages`、`timing.typing`、`memes.*`、`stickers.section`）

她在聊天软件里的说话习惯，站点的 bot 一直这样说（`channel_work/chat.rs`、`chat_stream.rs` 的 `channel_chat` 一支）；登记出来是为了别的端照同一套说。规则在 `myriad_merope::{speaking, talk_shape, timing, memes, stickers}` 和 `myriad_agent_rules::channel`，调用只做 JSON 转换（`calls/chat_app.rs`）。`Shape` 是 `talk_shape::Shape` 的 camelCase JSON：`{turns, messages, perTurn, single, charsMedian, charsP90, endMark, bang, laughEnd}`。

| 调用 | 输入 → 输出 |
| --- | --- |
| `speaking.chat_app_section` | `{}` → `{text}`：「## In a chat app」一节 |
| `talk_shape.room_of` | `{lines: [[说话人, 秒, 原话]]}`（旧的在前，不含她的）→ `{room: Shape \| null}`：不到 `ROOM_AT_LEAST`（8）条是 `null` |
| `talk_shape.usual` | `{}` → `{room}`：`CHAT_APP_USUAL`，人还没说够时照它 |
| `talk_shape.describe` | `{room, title}` → `{text}`：他们怎么打字，照实说 |
| `channel.as_messages` | `{text}` → `{messages}`：她的回复一行一条，空行去掉，超过 `CHAT_MESSAGES`（5）条的并进最后一条 |
| `talk_shape.messages_this_turn` | `{written, roll}` → `{most}`：这一轮最多发几条；`roll` 是 [0, 1) 的均匀数，由端给 |
| `talk_shape.goes_out_as` | `{lines, most, room?}` → `{messages}`：每条照那里的人的打法（句号、感叹号），超出 `most` 的接在最后一条后面；没有 `room` 照 `CHAT_APP_USUAL` |
| `timing.typing` | `{chars, roll}` → `{seconds}`：手机上打这么多字要几秒（最多 15） |
| `memes.read_kept` | `{line}` → `{known: {term, meaning} \| null}`：她记下的一行（`memes::kept_line`）读回来 |
| `memes.section` | `{talk, kept}` → `{text}`：`kept` 是她自己 source 为 `meme` 的那些行，读回后挑出 `talk` 里用到的（`known_in`），拼成「Words and memes you know」一节；一个也没有是 `null`。站点 `memes::section_for`、群的 `glance` 也是这三步 |
| `stickers.section` | `{meanings, leftThisMonth}` → `{text}`：这一轮能发的贴纸（编号从 1）和这个月还能做几张；都没有是 `null` |

- **一轮怎么发**（站点 `channel_work/chat.rs`；`sending.goes_out` 一次做完这几步，另加长度上限和复读截断）：`channel.as_messages` 拆行 → `talk_shape.messages_this_turn` 掷这轮发几条 → `talk_shape.goes_out_as` 照对方的打法（`room_of`，不够时 `usual`）→ 每条先显示正在输入 `timing.typing` 秒再发。

### 像不像本人在打字（`style.as_typed`、`style.likeness`、`style.noticed` 的 `likenessLines`）

熟人打几行就看得出不是本人在打：取哪些行、看多近的一段、到多远才算不像、她读到的那一节，只在 `myriad_merope::style` 写一份（站点 `merope/likeness.rs` 原样搬来，2026-12-14）。调用在 `calls/style.rs`。

| 调用 | 输入 → 输出 |
| --- | --- |
| `style.as_typed` | `{line}` → `{text}`：一行他们打的字本身说了什么（`style::as_typed`）：去掉首尾空白，开头是「（回复…）」引用的去掉引用；剩下为空、或整行是 `[…]`（只发了图或贴纸）是 `null` |
| `style.likeness` | `{lines: [{at, content}], now}` → `{unlike, text}`：`lines` 是他们在一处的话，新的在前，至多 `likenessLines`（1500）行，由端读好截好（核心不再截）；`at`、`now` 是 Unix 微秒。从最前面起 `now` 之前 15 分钟内的行（`LIKENESS_NOW`）各取 `as_typed`，至多 6 行（`LIKENESS_RECENT`），对比 1 小时以前（`LIKENESS_USUAL`）的全部行（`style::likeness`）。`unlike` 是这几行偏离他们平常打法的程度，按他们自己平常的偏离算（`style::unlike`）；平常的不到 `knownAfter`（100）行、新的不到 `tellsAfter`（30）个字时是 `null`。`text` 是 `unlike` 不低于 `noticedAt`（3.0）时她读的「## Not quite like them」一节（`style::likeness_section`，就是 `style.noticed` 的 `text`），否则 `null` |
| `style.noticed` | `{}` → `{knownAfter, tellsAfter, noticedAt, text, likenessLines}`：`style::KNOWN_AFTER`、`TELLS_AFTER`、`NOTICED_AT`、`NOTICED`，新加的 `likenessLines` 是 `LIKENESS_LINES`（1500）：`style.likeness` 一次最多看几行 |

- 读哪一处、读哪些行是端的：按 `likenessLines` 取他们在这一处最新的行交进来。`unlike` 只要算得出就给，没到 `noticedAt` 时只是 `text` 为 `null`；她读到这一节以后怎么想、说不说，是她自己的判断。

## 她怎么说（`speaking.soul`、`persona.flatten`、`sending.*`、`draft.*`、写法提示）

她在哪一端说话都是同一个人：soul 只在核心拼一处，她的性格文字只在核心扁平化一处，一条回复发出去成几条、每条打多久的字也只在核心算一处。随机数都由调用方传进来；问模型、发消息、显示正在输入、等多久都留在各端。2026-11-03 从站点后端（`merope/mod.rs` 的 `resolve_speaking_soul`、`merope/timing.rs`、`merope/draft.rs`、`merope/onboarding_prompts.rs`、`channel_work/chat.rs` 的拆条）、站点前端（`onboardingTypes.ts` 的 `flattenPersona`）和原生（`ChatReplyLimit.swift`、`SpeakingRules.flattened`）搬来。

| 调用 | 输入 → 输出 |
| --- | --- |
| `speaking.home` | `{at: "site", name}` 或 `{at: "mac"}` → `{home: {place, line?}}`：她住在哪。站点传站名（`speaking::site_name` 取的），Mac 传 `mac`；子机不调它，原样传主机给它的 `home` |
| `speaking.soul` | `{name, personality, home}` → `{text}`：她说话时的 soul（名字、按 `home.place` 写的人设契约、性格、`home.line`）；名字和性格都空是 `null`。住在站点时和站点原来拼的（`format_persona` 加空行加 `site_line`）逐字节相同 |
| `speaking.contract_at` | `{place}` → `{text}`：住在 `place` 时的人设契约；`this site` 就是 `speaking.contract` |
| `speaking.day_section` | `{hoursSinceAnyone?, hoursSinceLearned?, feeling?}` → `{text}`：「## Your day」：这之前上一次有人来是多久以前（不到一小时不说；一天里没人来不给）、上一次学到新东西是多久以前（没有就说还没有）、今天让她怎样（`feeling` 是 `elsewhere::own_feeling`，只说成话，持平不说；端上不知道就不给）。她和谁说过话、说得怎样在「Since you got up」那一节（`elsewhere`），不在这里 |
| `elsewhere.since_up_section` | `{heard, moved, stung?, firstMet?, since, facing, now}` → `{text}`：「## Since you got up」，她起床以后和别人的谈话，只说怎样、不说是谁。`heard` 是别人发给她的每条 `[{person, place, at}]`，`moved` 是她对谁的情绪每次变动 `[{person, at, cause, feltAfter}]`（`cause` 照记下的原样，`feltAfter` 是变动后的 emotion 减去 50），`stung` 是心里的疙瘩 `[{person, place, weight, since, mended?}]`，`firstMet` 是今天第一次来的人，`facing` `{person, group?}` 是眼前这位（不算进去）；`place` 是 `{kind: "private"}`、`{kind: "group", venue}`、`{kind: "work"}`；`person` 是端上自己的键，只用来分开人，不进提示 |
| `elsewhere.own_feeling` | `{pushes: [{at, valence}], now}` → `{feeling}`：今天让她怎样（起床以后对任何人的每次情绪推动，越早越淡），交给 `speaking.day_section` 的 `feeling` |
| `elsewhere.own_feeling_is_low` | `{feeling}` → `{low}`：今天让她低落到会收窄她（像累了那样，回想只按说过的找）：`feeling` 不高于 -10 |
| `elsewhere.own_feeling_words` | `{feeling}` → `{words}`：今天让她怎样的一句话，给判断读的事实（站点意识的 `today_left_you`）：25 以上 `in really good spirits`、10 以上 `a little pleased`、-25 以下 `hurting`、-10 以下 `a little stung`，中间是 `null` |
| `chat.history_content` | `{content}` → `{text}`：存下的一条消息作为单独一条回到她面前时的样子：先照 `chat.safe_content` 去掉附带的指令和 Work 标记，再每行去首尾空白、去掉空行，用换行连起来（她的旧回复不再带空行进下一轮） |
| `persona.flatten` | `{persona, language}` → `{text}`：她存着的人设（`persona_json` 原样传，旧的 `traits`、`voice` 也认）先照站点设置页读的那样规整（列表拆开、去空白、去空项、每项最多 12 条），再变成一段性格文字，标签按她的语言（`persona.language`，没有的按英文）；和站点前端 `personaFromApi` 加 `flattenPersona` 逐字节相同 |
| `sending.goes_out` | `{reply, room?, rolls: {split, typing}}` → `{messages: [{text, typingSeconds}], stopped}`：一条回复发出去的几条（长度上限和复读截断、拆条、照那里的人打字去掉句号和感叹号），每条打字要几秒（和 `timing.typing` 同一条规则）；`room` 是 `talk_shape::Shape`（没有就按聊天软件里常见的），`typing` 每条一个，缺的按中间值。第一条的打字时间各端减去她想的那段时间 |
| `sending.limit_take` | `{used, piece, raw}` → `{used, stop, kept}`：流式回复每来一段问一次；`stop` 是 `length`（超过 8192 个估算 token，`kept` 是说到的全部）或 `loop`（`kept` 是第一圈），`null` 就接着收 |
| `timing.where_she_is` | `{inTalk, maySleep, wakesIn?, freeIn?}` → `{at}`：消息来时她在哪（`inTalk`、`free`、`busy` 带 `freeIn`、`asleep` 带 `wakesIn`）；`wakesIn` 用 `timing.asleep_at` 算 |
| `timing.until_read` | `{at, text, u1, u2}` → `{seconds}`：她看到并读完这条要几秒（按 `text` 的字符数） |
| `draft.ask` | `{said, draft, came: [{who, text}]}` → `{ask: null \| {system, input, schemaName, schema, withinSeconds}}`：她写的时候对方又说了，发前再看一眼要问的；什么都没来就是 `null`，照发 |
| `draft.send` | `{answer?}` → `{send}`：她的回答（超时就不给）读成发不发；读不出或没回答都照发 |
| `bits.ask` | `{soul, group}` → `{system, schemaName, schema}`：夜里回想一天的对话时写梗、印象（`us`、`lands`）的提示 |
| `self_story.ask` | `{soul, records, tally, before}` → `{system, input, schemaName, schema}`：每周写自述的提示；`records` 是 `[{id, row, line, missed}]`，`before` 是上次的 `[{text, restsOn}]` |
| `self_story.checked` | `{answer, records, tally, before}` → `{claims}`：她写的自述里守了约定的那些，一条都不算数时是 `null` |
| `onboarding.tags_system`、`onboarding.name_system`、`onboarding.persona_system`、`onboarding.import_system`、`onboarding.visual_design_system`、`onboarding.observe_portrait_system` | 人设生成各步的系统提示：`name_system` 要 `{nameStyle}`，`observe_portrait_system` 要 `{language, gender}`，其余 `{}`；→ `{text}` |

- **一致性对照** `crates/conformance/v1/voice/`：每个调用一份。`persona.flatten` 的输出和站点前端的 `personaFromApi` 加 `flattenPersona` 实跑的结果对过，`speaking.soul` 住在站点时和站点拼的对过；其余照规则写、经 C 入口录下。`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-core-ffi voice` 重写输出，只随一次写明理由的改动用。
- **先加后删**：`speaking.persona`、`speaking.contract`（契约写死「this site」）留到各端都换成 `speaking.soul` 再删。

### 她回看自己时读哪些记录（`self_story.records`、`self_story.limits`）

每周写自述（`self_story.ask`、`self_story.checked`）用的 `records` 和 `tally` 怎么从她存下的行里取出、分类、计数，只在 `myriad_merope::self_story` 写一份（站点 `self_story.rs` 原样搬来，文字逐字节相同，2026-12-14）。调用在 `calls/voice.rs`。各种行由端自己读（每种新的在前，读多少照 `self_story.limits`），交进来。

| 调用 | 输入 → 输出 |
| --- | --- |
| `self_story.records` | `{since, experiences: [{at, row, line?, missed?}], corrected, views, ended, days, made, others: [{at, row, line, missed}], othersTally}` → `{records: [{id, row, line, missed}], tally}`：`self_story::records`。`corrected`（被指出错的）、`views`（她的看法）、`ended`（结束了的想要）、`days`（她的日记）、`made`（她出的题，按出题先后新的在前，`at` 是最后改动的时刻；`evidence` 读不成一道题的不算）都是 `[{at, id, content, evidence?}]`；`experiences` 里没有 `line` 的不算一件经历，`missed` 不给是 `false`；`others` 是别人怎么接她的话，端上已经写好的记录，原样并进来（不按 `since` 筛），`othersTally` 是它们的计数（任意 JSON，原样放进 `tally.howOthersTookYou`）。时间都是 Unix 微秒；除 `others` 外只取 `since` 以后的。`records` 按时间旧的在前、编号 `r1`、`r2`……，`row` 是它所在的那一行；`tally` 是 `{songs, notes, findingOut, shownWrong, howOthersTookYou}`：听歌、笔记、查东西三类经历各按她喜欢的程度计数，被指出错几次。两者原样交给 `self_story.ask`、`self_story.checked` |
| `self_story.limits` | `{}` → `{windowRows, experiencesRead, correctedRead, viewsRead, endedRead, daysRead, madeRead, everySeconds, longestSeconds, fewest, callWithinSeconds, tries}`：`self_story` 的 `WINDOW_ROWS`（经历最多读 3000 行）、`EXPERIENCES_READ`（铺开取 120 条）、`CORRECTED_READ`（50）、`VIEWS_READ`（40）、`ENDED_READ`（20）、`DAYS_READ`（14）、`MADE_READ`（20）、`EVERY`（上次回看过了 7 天再看）、`LONGEST`（第一次、也是每次最远看 14 天）、`FEWEST`（不到 5 条记录说不出什么）、`CALL_WITHIN`（一次写最多等 60 秒）、`TRIES`（一晚试 2 次：头一次没守约定再试一次） |

### 她自己的精力和这一天的事实（`self_state.derive`、`self_state.readings`）

她自己的状态，不对着任何人：精力和她这一天的事实，现算、不存，只在 `myriad_merope::self_state` 写一份（站点 `merope/self_state.rs` 原样搬来，站点和客户端都调这里，2026-12-14）。调用在 `calls/self_state.rs`。谁什么时候和她说过话、她上次学到新东西是什么时候、今天让她怎样，各端从自己的库里读。

| 调用 | 输入 → 输出 |
| --- | --- |
| `self_state.derive` | `{at?: {asleep, sinceUp, untilBed}, hour, minute?, contacts, lastLearned?, feeling?}` → `{energy, facts: {localHour, localMinute, peopleRecently, hoursSinceAnyone, hoursSinceLearned, feeling}}`：`self_state::derive_at` 加 `with_last_learned`、`with_feeling`。`at` 是她在自己这一天的哪儿（就是 `timing.her_day_at` 给的，分钟），不给就按她平常的作息（01:30 睡、08:30 起）在 `hour` 点算（`usual_day_at`）；`hour`、`minute`（不给是 0）是她时区的钟点。`contacts` 是每个人上次和她说话是几小时前（只给最近一天的）；`lastLearned` 是上次学到新东西是几小时前，不给就是从没有；`feeling` 是 `elsewhere.own_feeling` 给的，不给是 0。`energy` 0–100（至少 5）：她这一天这时的精力减去每人 12 × e^(−小时/1.5)；`peopleRecently` 是 6 小时内说过话的人数，`hoursSinceAnyone` 取最近的一个，一天里没人是 `null`，`hoursSinceLearned` 从没有是 `null` |
| `self_state.readings` | `{energy, facts: {localHour, localMinute, peopleRecently, hoursSinceAnyone?, hoursSinceLearned?, feeling}}` → `{tired, proactiveCooldownSecs, recallBreadth, view}`：`energy`、`facts` 就是 `self_state.derive` 给的（`facts` 之后可以改过）。`tired` 是 `energy` 低于 40；`proactiveCooldownSecs` 是主动开口之间至少隔几秒，180 ×（1 + 3 ×（1 − energy/100）²）取整；`recallBreadth` 是回想按联想放多宽，累了或 `feeling` 不高于 -10（`elsewhere.own_feeling_is_low`）是 0.5，否则 1.0；`view` 是给决策模型看的事实（`SelfState::facts_view`），键是下划线写法：`local_time`（`HH:MM`）、`people_recently`、`hours_since_anyone`、`hours_since_learned`（小时取一位小数，可以是 `null`），今天让她有点怎样时才有 `today_left_you`（`elsewhere.own_feeling_words` 的那句话） |

- **分数不进提示。** 给模型看的只有 `view` 里的事实；累不累、好不好奇、怎么做怎么说是模型自己判断。`tired`、`proactiveCooldownSecs`、`recallBreadth` 是系统自己转的旋钮，管花费和打扰。
- `view` 是 `FactsView` 序列化的原样，和本文档别处的 camelCase 不同，端上原样交给模型，不要改键名。

## 她写东西时读的提示（`chat.reply_instruction`、`speaking.proactive_*`、`views.*`、`wants.*`、`inner.*`、`doing.*`、`explore.*`、`curiosity.*`、`sharing.*`、`chat_remember.*`、`remembering.*`、`chat_days.*`、`heard.*`、`life.*`、`pace.*`）

她回话的收尾、先开口、夜里和聊完以后给自己写的东西，用的提示只在 crate 里写一份；经 FFI 的端调这些拿原文，不留副本（原生用检查拦副本）。调用只做 JSON 转换（`calls/prompts.rs`）。`soul` 是她的整段灵魂（`speaking.persona` 给的那段）。除特别说明，输出都是 `{text}`。

| 调用 | 输入 | crate 函数 |
| --- | --- | --- |
| `chat.reply_instruction` | `{}` | `chat_history::CHAT_REPLY_INSTRUCTION`：聊天回复的收尾 |
| `speaking.private_prompt` | `{soul, sections: [{part, text}], words, beside?}` | `private_prompt::system`、`their_message`：私聊一轮的整段提示，输出 `{system, message}`。`part` 是 `private_prompt::Part` 的 camelCase 名字（`addressee`、`innerMomentAgo`……）；各节按 `Part` 声明的顺序排，同一 part 保持交进来的顺序，空节不放，回复指令在最后；`beside`（在看的页面、附件）围起来跟在他们的话后面；不认识的 part 拒收 |
| `speaking.proactive_system` | `{soul, mind, recent}` | `speaking::compose_proactive_system`：`mind` 是一轮聊天戴的那几节，`recent` 是她最近没被问就说过的（新的在前） |
| `speaking.proactive_user` | `{gist, happened?}` | `speaking::compose_proactive_user`：她想说的，和告诉她的那件事（谁说的话归谁） |
| `speaking.said_lately_line` | `{minutesAgo, theyWroteSince, line}` | `speaking::said_lately_line`：`recent` 里的一行 |
| `speaking.said_of_herself_section` | `{said: [{said, ago}]}` | `own_said::section`：她说过的、这次谈话碰到的自己的话（只取 `audience.admits(行的听众, present)` 为真的 `self_said` 行），`ago` 照 `doing::ago_text`；段落标 `saidOfHerself`；没有是 `null` |
| `speaking.found_out_section` | `{notes}` | `speaking::format_found_out_section`；没有是 `null` |
| `speaking.share_section`、`share_links_section` | `{songs}`；`{songs: [[那一行, 链接]]}` | `speaking::format_share_section`、`format_share_links_section`；没有是 `null` |
| `views.system`、`wants.system`、`inner.system`、`inner.system_for_group`、`doing.choice_system`、`explore.wonder_system`、`curiosity.wonder_system`、`sharing.system`、`sharing.come_back_system`、`chat_days.day_system`、`life.own_day_system` | `{soul}` | 各模块的 `system`（`life::own_day_prompt`） |
| `inner.system_for` | `{soul, private}` | `inner::system_for` |
| `views.where_from` | `{evidence: [string\|null]}` → `{sites: [string\|null], apart: {works, makers, sites}}` | `views::where_from`：每晚回看时这些经历来自哪里。`evidence` 是每条经历存下的 evidence（`thing` 和它那类留下的），按给的顺序；`sites` 是每条的来源站点（几处用「, 」连，读不出或说不出是 `null`），放在那条经历旁边；`apart` 是这些经历一共来自几个不同的作品、艺人或作者、站点：同一首歌（歌名加歌手）在哪听都算一个作品，一本书的各章算一个，查东西是读过的每一页，只想了想没查的不算。作为事实给她看，不设门槛、不加减分。`views.system` 的提示按这个形状读回看的输入：顶层 `apart` 就是这里的 `apart`，`experiences` 里第 i 条带 `site`，值是这里的 `sites[i]`（`null` 就不放） |
| `inner.schema_for` | `{private}` | `{schema}`：`inner::schema_for`；私聊的 `keep` 每件答 `when`（`by`、`at`、`whenever`）和 `inHours`，群里的仍答 `dueInHours`（`inner.system_for_group` 不变） |
| `inner.due` | `{when, inHours, now, zone}` | `{at, until}`：`inner::due`，私聊里一件挂着的事什么时候提：截止前留时间，发生之后再问，落在她时区的 9–22 点，至少隔一小时；没时间、超出 1440 小时、截止前没有这样的时刻时 `at` 是 `null`；`until` 是截止的时刻，过了就不再提，只有 `by`（且在 1440 小时内）有 |
| `doing.digest_system` | `{soul, what, why, how}` | `doing::digest_system` |
| `explore.think_system` | `{soul, question}` | `explore::think_system` |
| `explore.step_system` | `{search, searchIsWikipedia, read, video}` | `explore::step_system`（`reading::Senses`） |
| `curiosity.digest_system` | `{soul, why}` | `curiosity::digest_system` |
| `sharing.reason`、`sharing.come_back_reason` | `{what, why}` | `sharing::reason`、`come_back_reason` |
| `chat_remember.extract_system`、`settle_system` | `{existing, theirs?, dated?, asked?}`、`{known, theirs?}` | `chat_remember::extract_system_prompt`、`settle_system_prompt`；例子的语言按 `theirs`（对方这句、这一段对方的话）选（`chat_remember::Examples::for_words`）：有汉字、没有假名和谚文是中文例子，其余是英文例子；不给 `theirs` 是中文例子，和以前一个字节都不差；`dated: true` 时多问每条事实发生在什么时候（`extract_system_prompt_dated`，`happened` 规则同整理的前半句），给每轮就记、不整理一段的端用；`asked: true` 时多问对方要她以后别记什么（`notToKeep`，`extract_system_prompt_asked`），两个都给时先问发生在什么时候、再问别记什么（`extract_system_prompt_dated_asked`）；`asked` 不给就是 `false`，问的和以前一个字节都不差 |
| `chat_remember.extract_schema` | `{dated?, asked?}` | `{schema}`：`chat_remember::extract_schema`；`asked: true` 多一个必答的 `notToKeep`（`[{fact, evidence}]`，最多 `MAX_ASKED` 条），用 `chat_remember.read_not_to_keep` 读，和 `dated` 可以一起给；`dated: true` 是 `extract_schema_dated`，每条事实多一个必答的 `happened`（`{from, to, about}`，不知道时 `from` 空），读法同整理（`nodes.standing_read`）；回答里还有必答的 `own`：她在回复里说到她自己的（`{line, evidence, concepts}`，不设条数），各端写成来源 `own_said::SOURCE`（`self_said`）的她自己的记忆，存在 `audience.own_said` 给的听众下（群里说的是 `own`，私聊里说的是那个私聊），`evidence` 要在她这句回复里；同一句不重复存，去重只比这一处能听到的 `self_said` 行（`audience.admits(行的听众, present)`），所以私聊里存过的一句，在群里再说时照样存成 `own`。写入时发给模型的那段输入（各端自己拼，和 `userText`、`reply`、`today` 并列，不是这个调用的输入）可以多一个 `yours`：她之前存下的、这句回复碰到的自己的话，只取 `audience.admits(行的听众, present)` 为真的行，之前存的 `line` 原文组成的字符串数组，最相关的在前；没有就不给 |
| `chat_remember.read_not_to_keep` | `{answer, theirs, askedBefore, saidByThem?}` → `{asked: [{fact, evidence, said?, replaces}], unread}` | `chat_remember::read_not_to_keep`、`not_to_keep_unread`：`answer` 是整个回答（解开的 JSON，不是文字），`theirs` 是对方的原话（几条合成一句时换行照留，条目的 `evidence` 跨行也认）；`saidByThem` 是每一行是不是对方说的，回答按行答（每条带 `said`，整理一段）时才给，这时 `askedBefore` 给对方以前要她别记的。逐句抽取不给 `saidByThem`，`askedBefore` 给 `[]`：它没看过以前的要求，对方一字不差地再说一次也是一件事（还没办的「可以记了」要作废），重复由存的那一步认。坏一条（缺字段、原话里没有、太长）只去掉那一条，以前问过的、重复的不再给。`unread` 是读不出：回答不是对象，`notToKeep` 有而不是数组（`null` 也算），或者有条目而没有一条站得住；这时 `asked` 是空的，但不能当没有要求，要当失败重试。没有 `notToKeep` 这一项、空数组、只有以前问过的，都不是读不出 |
| `not_to_keep.sources` | `{}` → `{asked, leftAlone}` | `not_to_keep::ASKED_SOURCE`（`asked`，以后别记的要求）、`LEFT_ALONE_SOURCE`（`left_alone`，先别找我）：这两种行只管拦住，不是事实，不参与召回、已知和淡出，删和撤回照常 |
| `not_to_keep.parts`、`not_to_keep.input` | `{items}` → `{parts: [{from, to}]}`；`{asked, who?, items}` → `{input}` | `not_to_keep::parts`（一次最多问 24 条、12000 字，哪条都不截，`to` 不含）、`not_to_keep_input`（就是发给模型的用户消息，一段 JSON 文字；`who` 是条目里有别人（群里）时对方在里面的名字）。凡是要写下对方说过的内容，都先过这一步 |
| `not_to_keep.system`、`not_to_keep.schema`、`not_to_keep.read` | `{}` → `{text}`；`{}` → `{schemaName, schema}`；`{raw, items: 条数}` → `{drop}` | `not_to_keep_system`、`not_to_keep_schema`、`parse_not_to_keep`：`drop` 是要留在外面的下标，读不出是 `null`（不是空数组），当失败重试，不放行 |
| `not_asked.system`、`not_asked.input`、`not_asked.schema`、`not_asked.read` | `{}` → `{text}`；`{line, asked}` → `{input}`；`{}` → `{schemaName, schema}`；`{raw, asked: 条数}` → `{notAsked}` | 群里抽出的要求再看一遍是不是真的要她别记：`notAsked` 是不算的下标，读不出是 `null`，当失败重试 |
| `chat_remember.already_system`、`remembering.system`、`chat_days.pick_system`、`heard.system`、`explore.compare_system`、`life.concepts_system` | `{}` | 同名函数（`life::CONCEPTS_SYSTEM`） |
| `wants.schema`、`inner.schema_for_group`、`chat_remember.already_schema`、`chat_days.day_schema`、`chat_days.pick_schema` | `{}` → `{name, schema}` | 回答格式（2026-12-14 起给出口，就是站点一直用的那几份）：`wants.system` 答 `wants::schema`（`name` 是 `wants::SCHEMA_NAME`，`merope_wants`），`inner.system_for_group` 答 `inner::schema_for_group`（`inner::SCHEMA_NAME`，`merope_inner`），`chat_remember.already_system` 答 `chat_remember::already_schema`（`ALREADY_SCHEMA_NAME`，`merope_chat_already`），`chat_days.day_system` 答 `chat_days::day_schema`（`DAY_SCHEMA_NAME`，`merope_chat_day`），`chat_days.pick_system` 答 `chat_days::pick_schema`（`PICK_SCHEMA_NAME`，`merope_chat_days_picked`） |
| `remembering.schema`、`remembering.read` | `{}`、`{output}` | `remembering::schema`（`{schema}`）、`remembering::parse`（`{cues, thorough, lookBack, aboutYou, range?, open?}`，读不出是 `null`） |
| `remembering.limits` | `{}` → `{remembered, thorough, eachTry, several, lookBack, lookBackThorough, thinkWithinSeconds, opensAfterSeconds, dayPickWithinSeconds, dayWriteWithinSeconds}` | `remembering::REMEMBERED`（一个回合记起几行）、`THOROUGH`（要全部翻一遍时）、`EACH_TRY`（几条线索各自先分到几行）、`SEVERAL`（多线索的回合最多几行）、`LOOK_BACK` / `LOOK_BACK_THOROUGH`（往回翻聊天时读几条，要全部翻时几条）、`THINK_WITHIN`（等回想判断多久，过了就只用字面想起的）、`OPENS_AFTER`（隔多久再来算重新开始聊）；`chat_days::PICK_WITHIN` / `WRITE_WITHIN`（挑往回翻哪几天等多久、写那天是什么样等多久） |
| `remembering.share` | `{tries: [{named, recent}], thorough, limit, brought}` → `{named, recent}` | `remembering::share`：第一遍是他们的话，后面每遍是一条线索；`recent` 是那一遍里只是凑数的行；`limit` 已按要不要全部翻一遍定好，`brought` 是他们的话勾起的行数。全部翻一遍时只要被找到的行合起来排；不然每遍先各分 `EACH_TRY` 行，再按合起来的名次补满 `room`。返回的 `recent` 是最后选中、哪一遍都没按内容找到的行 |
| `remembering.pieces` | `{text}` → `{pieces}` | `remembering::pieces`：一段话里搜索用的碎片，每个只出现一次，按字节序排好。三个字母以上的 ASCII 词（先转小写），加上中日文这类非 ASCII 字母数字的相邻两字。2026-12-14 起给出口，端不再照抄 |
| `remembering.overlap` | `{query, texts}` → `{overlap}` | `remembering::overlap`：`query` 的碎片在 `texts` 每一段里出现了几个，和 `texts` 一一对应。往回翻聊天时一次问完所有行，不要一行一调 |
| `remembering.excerpt` | `{message, query, maxChars}` → `{text}` | `remembering::excerpt`：长消息里值得给她看的部分：最贴 `query` 的那一行加前后各两行，用 ` / ` 连起来，截到 `maxChars` 个字符（Unicode 标量，不能是负数），前后有省略的各加 `…`。没有一行有内容时是空串 |
| `remembering.looked_back_section` | `{found: [{date, who, text}], group}` → `{text}` | 「翻到的」那一节：私聊是 `remembering::looked_back_section`，`group` 为真是 `looked_back_in_group_section`（别人的话写成 someone said）。`who` 是 `you`（她自己说的）、`they`、`day`（那天聊的是什么）；`found` 为空时 `text` 是 `null` |
| `remembering.reaches_back`、`remembering.about_her` | `{message}` → `{reachesBack}`、`{aboutHer}` | `remembering::reaches_back`（这句话是不是在往回问：上次、记得、last time……，是的话她先停下来回想）、`about_her`（是不是在问她自己：你最近、how are you……）。两份词表只在核心 |
| `wants.section` | `{wants: [{id, want, why, reach, longing, since, notes: [[时间, 话]]}], now}` | `wants::section`：`reach` 是 `on_your_own`、`with_others`、`beyond_you`，时间按 Unix 微秒；没有是 `null` |
| `pace.section` | `{pace: {day, usualMinutes, daysPastUsual, tone}, spentMinutes, lazedMinutes}` | `pace::section`：`tone` 是 `flat`、`even`、`keen`；没什么可说是 `null` |
| `pace.lazing` | `{}` → `{lazing: [[种类, 是什么]]}` | `pace::LAZING` |

接 `not_to_keep.*` 的端自己要有的三件（在站点 `merope/asked.rs`，是编排，不在核心出口里；不做会比站点多丢）：

- 一批的 `drop` 点了全部条目时，同一批再问一次，只丢两次都点名的。
- 一批读不出（或被拒答）时，逐条各问一次；还是读不出的那条算没判，不写、以后重试，别的照判出的来。
- 空条目（去掉空白什么都不剩的）先滤掉再分批，`drop` 的下标对的是滤过的。

### 一段私聊怎么切（`settle.*`）

私聊不逐句记短期，聊完一段从原话整理（`myriad_merope::settle_raw`）。这一段从哪读起、到哪为止、一轮给她看哪些行、停在长消息中间时下一轮从哪接，规则在 `settle_raw::stretch`，只写一份：站点直接用 crate（`merope/chat_remember/settle_raw.rs`），经 FFI 的端用下面五个调用。它们不问模型、不读库、不读钟；读行、记住读到哪由端自己做。

- 时刻是 Unix 微秒；消息 `message` 是端自己的 id，一律是字符串，核心只比相等。
- `gone` 是已经整理过的行（或不该由这一端记的），只当上文。`passed` 是这句里转来的别人的话在哪几段：`[{start, end}]`，UTF-8 字节位置，和 `segment.line` 的 `passed` 同一种记法。
- 端按这个次序做：`settle.looks_from` → 读行（`at` 之前最近 `before` 行，都算 `gone`；从 `at` 起最多 `atMost` 行，已读过的标 `gone`）→ `settle.up_to` 截断 → `settle.by_part` 切块 → `settle.pass` 定这一轮 → 整理的结果落库时，用 `settle.read_with` 把这一轮读过的行并进去，和 `rest`、`partway` 一起存。`partway` 那条消息还没读完，不算读过。
- 截完以后一行没整理过的对方的话都没有，就没有这一轮。`more` 没有值，就是这一段完了；有值，就从那里接着读，这时也要用 `settle.read_with` 把 `end` 之前读过的行并进去、清掉 `partway`，和新的起点一起存。漏了这一步，下一次会往前 120 秒又读到同一批行，原地打转。

| 调用 | 输入 → 输出 |
| --- | --- |
| `settle.looks_from` | `{read?: [{at, message}], from}` → `{at, before, atMost}`：`stretch::looks_from`。`read` 是最近整理过的行，`from` 是没整理过的从哪开始。从最近整理过的最后一行往前 120 秒找起（晚写进来的行不漏），不晚于 `from`；没有整理过的就从 `from` 往前 120 秒。`before` 是 `BEFORE_SHOWN`；`atMost` 是 `stretch::reads`：80 加上 `read` 的条数，读过的不占没读过的名额 |
| `settle.up_to` | `{lines: [{at, theirs, gone?, enough}], last, full?}` → `{end, more?}`：`stretch::up_to`。这一段到 `last` 那句和她接着说的为止，`end` 起的行是下一段的。`enough` 是这一行有没有够整理的话，由端用和排队时同一条判断算好（「对」不起一段）。`full` 是从 `at` 起读满了 `atMost` 行；读满了、这一段又没在其中结束时，`more` 是没读到的从哪开始（最后一行之后一微秒） |
| `settle.by_part` | `{lines: [{message, theirs, text, at, gone?, passed?}], partway?: {message, parts}}` → `{parts: [{line, text, gone, passed?}]}`：`stretch::by_part`。长行按 `settle_raw::line_parts` 每 1200 字切成几块（尽量断在句子、词的末尾），一行都不少；`line` 是它原来是第几行，`passed` 换算成块里的位置。`partway` 是上一轮停在哪条消息、它的头几块已经整理过：那几块标 `gone` |
| `settle.pass` | `{lines: [同上], more?}` → `{from, to, rest?, partway?: {message, parts}}`：`stretch::this_pass`、`left_after`。`lines` 是 `settle.by_part` 切好的块（各带原来那行的 `message`、`theirs`、`at`）。这一轮给她看 `from` 到 `to`（不含）：第一块没整理过的往前最多两块，到 `settle_raw::pass_end` 为止（对方 12 句，或双方合计 12000 字；整句都是转来的不算对方的话）。`rest` 是下一轮从哪开始（后面还有块就是那块的时刻，没有就是 `more`），没有就是这一段完了。`partway` 是停在哪条消息中间、它从头数有几块整理过了 |
| `settle.read_with` | `{had?: [{at, message}], read: [{at, message}]}` → `{read: [{at, message}]}`：`stretch::read_with`。原来记着的加上这一轮读过的：同一条只留一次，只留最后一行往前 120 秒以内的，按说的先后排（同一时刻的按给的次序） |

块的切法（1200 字、断在哪）是存着的 `partway` 的一部分：改它，正整理到一半的那条消息就接错地方，要当成不兼容的改动。

### 整理完一段以后（`keeping.*`）

一段聊天整理完（或没整理成），排队的那份任务变成什么样、她记着的事改哪几条，规则在 `myriad_memory::keep`，只写一份：站点直接用 crate（`merope/store/memory_jobs*.rs`、`store/memory.rs`、`store/memory_hers.rs`），经 FFI 的端用下面的调用。它们不问模型、不读库、不读钟，也不造编号；锁、事务、凭证和租约、她在不在、消息还在不在，由端自己看。先是三个一次算完的；要在半路问模型的，一步一步走，见本节最后。

- 起点（`from`、`saidFrom`、`unreadFrom`、`rest`……）是 Unix 微秒，原样留着。排队用的钟（`now`、`ready`、`untold` 的 `since` 和 `last`）也按微秒给，但只算到整秒：不足一秒的舍去，回来的都是整秒。
- 任务 `stretch` 是 `{from, saidFrom?, attempts, outcome?, ready, untold?: {times, since?, last?}, unreadFrom?, unreadTimes?, brought?: {since, own, times}}`：`from` 是没整理过的从哪开始；`saidFrom` 是分几轮整理时这一段原来从哪开始；`untold` 是「以后别记」那一问答不出来有几次；`unreadFrom`、`unreadTimes` 是之前没读成、等下一段一起带上的从哪开始、已经被带过几次；`brought` 是这一段带上了哪些。端把它原样存着，下次原样交回；空的字段不写。凭证和租约不在里面：每次 `do` 是 `done`，端都把它们清掉。
- `next` 是整理期间对方又说的：`{from, waiting, group?}`，`waiting` 是等着的行数（对方的和她的）。没有就不给。
- 一段的次序：到点 → `keeping.take_up`（`askHolds` 就看一眼它当初的前提还在不在，带上 `holds` 再问一次）→ 整理 → 在提交的事务里 `keeping.finish`；答 `write` 就先把这一段给的东西写下（每条都重新读一遍有效的记忆，再用 `keeping.apply_one`：前一条写下的，后一条要看得见），带上 `wrote` 再问一次 → 照 `giveBack`、`stretch`、`judge` 写，提交 → 做 `after` 里的几件。

| 调用 | 输入 → 输出 |
| --- | --- |
| `keeping.take_up` | `{stretch, next?, now, holds?}` → `{do: "take", stretch}`、`{do: "askHolds"}` 或 `{do: "done", …}`（同 `keeping.finish`）：`keep::take_up`。到点的一段拿去整理：次数加一，之前没读成的一起带上（起点往前挪）。三次用完的（进程可能死在最后一次上）不再整理，按没读成了结；它当初的前提已经不在时，什么都不留给下一段 |
| `keeping.finish` | `{stretch, next?, now, came: {how, rest?, letsGo?, why?, shown?}, holds, allThere?, givesUp?, wrote?}` → `{do: "write"}` 或 `{do: "done", stretch, holds, giveBack?: {since, until, otherwise}, judge, after, counts}`：`keep::finish`。`how` 是 `paused`（她关着或不在这里）、`stale`、`noChange`、`settled`（`rest` 是下一轮从哪开始，`letsGo` 是有没有收回哪几行）、`model`、`notTold`、`unreached`（`why` 是没问成的，`shown` 是问了没答好的）、`storage`；`why`、`shown` 是 `model_timeout` 这一类十二个词。`holds` 是当初的前提还在不在，`allThere` 是读过的消息还在不在：`settled` 时必须给，不给就报错（没有逐条读消息的，比如群里拿短期记录整理的，给 `true`），别的结局用不着，`givesUp` 是「以后别记」那一问要不要放弃。先后固定：前提没了算作废，盖过暂停、失败和消息没了；其次是暂停；其次是消息没了，按写库失败再试 |
| `keeping.apply_one` | `{held?: [{id, content, source}], asked?: [同上], told: {keep, fact?, supersedes?, settling?}}` → `{holdAsked, change: {superseded, settled, then, applied, mark} \| null}`：`keep::apply_one`。`held` 是这个受众此刻有效的记忆，新的在前；`asked` 是「以后别记」的单子，不分在哪说的。`keep` 是 `note`（短期）、`letGo`（只收回）、`lasting`（长期）、`asked`（以后别记）；`settling` 是这条事实由哪几条短期记录并成。`fact` 和 `supersedes` 要端先收好再给，见下。或者 `{held?, hers: {what, text}}` → `{insert \| null}`：`keep::apply_hers`，她这边的：`said`（她告诉对方的，每次都写）、`ofHerself`（她说自己的）、`putOnto`（对方推荐给她的），后两种 `held` 里已有同样的字就是 `null` |

`do` 是 `done` 时：

- `holds` 说任务里现在装着哪一段：`same` 是还是这一段（`next` 并进来，起点以 `stretch.from` 为准），`next` 是换成期间又说的那些，`nothing` 是空了（这时 `stretch` 里没有 `from`）。
- `giveBack` 是带了两次仍读不了的那几段，从 `since` 到 `until`（不含）：在保存点里照原样留下或逐行退回，成了就存 `stretch`；没成就回滚保存点，改存 `otherwise`，也不做 `givenBack`。
- `judge` 是要不要接着拿「以后别记」判这一段的行。
- `after` 是提交以后做哪几件：`names`（看这一段里名字怎么念）、`lookAgain`（对方收回的再看一次）、`hide`（把收回的行在节点上藏起来）、`nodes`（记下的挂上节点，还有「现在」）、`givenBack`（退回的那些挂上节点）。`counts` 是计数用的：`unreadable`、`askedAgain`、`leftUnread`、`broughtAlong`。

`told.fact` 和 `told.supersedes` 按字比：`held`、`asked` 的 `content` 原样给，核心自己先用 `diary.compact_summary` 收一遍（去掉不该留的、空白并成一格、最多 240 字），而 `told` 里的字核心不收，端要先收成同样的形式，否则认不出是同一条：该取代的取代不了，已经有的再写一行。站点在读模型的回答时收：单句的在 `chat_remember.rs` 的 `parse_chat_memory_update`（`fact` 过 `compact_summary`；`supersedes` 只收和给模型看的那几条一字不差的，那几条已经收过），整理一段私聊的由 `settled.given` 收好，拿短期记录整理的在 `chat_remember/settle.rs`，照原样留下的在 `store/memory_jobs_settling.rs`。`hers` 不同，`text` 和 `held` 的 `content` 都原样比，两边都要先收好。

`change` 照这个次序写：`holdAsked` 先记下等第二次看；`superseded` 退休成 `superseded`，`settled` 退休成 `settled`，都指向 `then` 里的那一条。`then` 的 `do` 是 `insert`（写新的一行：`{kind, source, speaker, importance, heardBy}`，`heardBy` 是 `here`、`noOne`、`own`，或 `asOwnSaid`，即照 `own_said::kept_for`）、`held`（`by` 那一行已经说了，不再写；`heldTo` 是又要求了一次，不再等着被放下）、`letGo`（只是收回；`hold` 是要等第二次看）。`applied` 是她记着的事变了没有，`mark` 是要不要记下「这一句已经整理过，更早的不再算」。插入时同文去重、超过上限的淡出，还是端看着库做。

#### 一步一步走的（`keeping.step`）

有的规则走到一半要问模型、要等、要看还剩多少时间。这些核心自己都不做：它说要什么，端去做，把拿到的交回来，直到做完（`keep::step`）。现在有三件走这条路：「以后别记」这一问（`keep::not_to_keep`：要记的几条里，哪几条说到了对方不让记的），整理一段私聊的一轮，从读第一行到可以提交为止（`keep::pass`），和提交以后，把长期记下的挂上她的节点、写他的生活现在怎样（`keep::pass::nodes`）。站点线上还没有换过来，只在测试里和原来的 `merope/asked.rs`、`chat_remember/settle_raw.rs`、`memory_nodes/facts.rs`、`memory_nodes/standing.rs` 对着跑。

| 调用 | 输入 → 输出 |
| --- | --- |
| `keeping.not_to_keep_begin` | `{owner, asked, items, of, who?, timed?}` → `{state, wants}` 或 `{wants, done}`：`step::not_to_keep`。`owner` 是谁的、记在谁账上；`asked` 是「以后别记」的单子；`items` 是要看的几条，什么都没说的（空白）不问；`who` 是 `items` 里还有别人时对方在里面叫什么。`of` 说这几条是什么：`again`（要记的，没判成还会再来）、`now`（要记的，只有这一次）、`held`（已经记着的，没判出来的留着）。`timed` 是有没有截止，截止由端拿着 |
| `keeping.pass_begin` | `{owner, from, last, read?, partway?, placing}` → `{state, wants, turn}`：`step::pass`。只管一对一的私聊，群不走这里。`owner` 是谁的、记在谁账上；`from` 是没整理过的从哪一刻起，`last` 是这一段最后一句的时刻（微秒）；`read` 是最近整理过的行 `[{at, message}]`，`partway` 是上一轮停在哪条长消息中间 `{message, parts}`，两样都是上一轮 `done` 给的，照 `stretch::read_with` 并好；`placing` 是问她这一段该放到哪几个节点上时的系统提示词和回答的格式 `{system, schema}`，由端给，核心原样放进那一问，必须给 |
| `keeping.nodes_begin` | `{owner, audience, of}` → `{state, wants, turn}`，`owner` 不是正数的直接给 `{wants, done}`：`step::nodes`。只管一对一的私聊：`audience` 只收 `personal:…`。`owner` 是谁的、记在谁账上；`audience` 是这段私聊在她的节点上记在哪个范围下，由端照站长是谁算好。`of` 是下面两样之一。`{committed: {theirKey, facts: [{fact, topic?, standing?}]}}`：一轮刚提交的，先挂节点再写「现在」；`theirKey` 是他自己那个节点的键（`person:…`），`fact`、`topic`、`standing` 照 `updates` 里的，只是收回的（没有 `fact`）不给。`{put: [{memory, text, standing?, replaced?}]}`：已经挂好的（逐行退回的、认领时后台那次），只写「现在」；这时她的心智端已经占着，核心不说 `holdMind` 也不说 `letGoMind`，做完了由端自己放 |
| `keeping.step` | `{state, got, turn?}` → 同上：`step::step`。`got` 是下面几样之一：`{left}`、`{answer}`、`{failed}`、`{waited: true}`、`{started: true}`、`{read}`、`{mind}`、`{wrote}`、`{wroteRows}`、`{cut: true}`。上一次给了 `turn` 的，连它一起送回来；没给的不送 |

- `state` 是走到哪了，端原样存着、原样送回，不看里面。里面是对方说过的话：只放内存，不写日志、不落盘。
- 拿到的不是它要的那一种，报错。`state` 只查它指的地方对不对：正在问的是不是它说的那一批，每条的位置是不是从小到大，记下要去掉的、没判出来的是不是都在这几条里，试的次数有没有超；对不上也报错。少了什么查不出来：比如 `out` 被清空，它就当前面没有一条要去掉。所以端不能改它。
- 严格一问一答：上一次的结果送回来、拿到新的 `state`，才做下一件；一个回答只能送一次，用过的 `state` 不再用。送了两次，或拿旧的 `state` 再送，只要种类对得上，核心看不出来，会照着往下走。
- `wants` 按给的次序做。`note` 和 `letGoMind` 不用交回什么；别的一次只有一件，总在最后，它的结果就是下一次的 `got`。有 `done` 时 `wants` 里只剩不用交回的，照样要做。

| `want` | 端做什么 | `got` |
| --- | --- | --- |
| `ask` | 问一次模型：`operation`、`source`（记账用的名字和来源）、`owner`、`voice`（`judge` 是又快又小的那个）、`shape`（格式怎么给：`byProvider`、`strict`、`inPrompt`）、`cached?`（`{until?, session, kept}`，系统提示词缓存到哪、留多久）、`outputAtMost?`、`within`（最多等多久，微秒）、`system`、`input`、`schemaName`、`schema`。`readByAsker` 为真时，回来了不算答了，等 `note` 说了才算 | 回答原样给 `{answer}`；没成给 `{failed}`，`model_timeout` 这一类十二个词之一，不带上游说了什么 |
| `wait` | 等 `long` 微秒 | `{waited: true}` |
| `startDeadline` | 从**这一刻**起再过 `after` 微秒，记成 `deadline` 这个名字的截止：`pass` 是整轮的，`look` 是「再看一眼是不是收回了」的，每看一回重新起一次；`place` 是把这一段放到她的节点上的，见下面的 `within` | `{started: true}` |
| `leftUntil` | **这一刻**离 `deadline` 之后 `more` 微秒还剩多少，过了给 0 | `{left}`（微秒） |
| `read` | 读一样东西，见下面「整理一轮」和「挂上节点，写现在」的表 | `{read}`，读不出来给 `{read: "failed"}`（`keptUnder`、`now`、`herClock`、`newTopicKey` 和 `syncNow` 不收） |
| `holdMind` | 占住她的心智。核心不拿着它，只说什么时候要、什么时候放 | `{mind}`：占到了给 `true`；她这时在别的端上，给 `false` |
| `letGoMind` | 放开 | 不用交 |
| `write` | 写一样东西，见下面「放到她的节点上」和「挂上节点，写现在」 | `{wrote}`：写成了没有；`putOnNodes` 写成了给 `{wroteRows}` |
| `timeLeft` | **这一刻**看离截止还剩多少，过了给 0。等完了才会要，别提前量 | `{left}`（微秒） |
| `note` | `what` 是 `judged`：上一次 `ask` 的回答读得懂。端留着那次是怎么问的，这时记下「刚有一次判断答上来了」。一直问不出来的要不要放弃，看的就是这个；漏了，该放弃的会一直放不下 | 不用交 |

「以后别记」的规则：一次最多问 24 条、12000 字，多的分批；一批里全要去掉的再问一次，只去掉两次都点到的；一批读不出或被拒的，逐条问；`again` 和 `now` 里没判出来的，被拒的再问一次，最后还要有一次问得通（拿一条已经判过的去问），才当作「不记」放下。每一问最多试三次，中间等 2 秒、4 秒；剩下不到 2 秒就不问，算没等到。

「以后别记」的 `done` 是 `{how, …, counts}`：

- `how` 是 `told`：`out` 是要去掉的，`untold` 是没判出来的，都是在 `items` 里的位置。`again`、`now` 两样都不记；`held` 的 `untold` 留着，`why` 是为什么没判出来。`shown` 是问了没答好的第一样。
- `how` 是 `model`（`why`）或 `unreached`（`why` 是没问成的，`shown` 是问了没答好的）：这几条现在一条都不能记。和 `keeping.finish` 的 `came` 用同样的词；算不算 `notTold` 由端定。
- `counts` 是计数用的：`asks`、`lookedAgain`、`allLeftOut`、`leftOut`、`unanswered`、`notWritten`、`of`（问了几条）。

单问「以后别记」时没有编号，次序靠端自己守：同一时刻只有一件在外面。整理一轮有编号（下面的 `turn`）。接 Mac 前要定：前一样要不要也编上。

**整理一轮（`keeping.pass_begin`）**

`state` 里是开始时给的，和到现在为止拿到的每一样，按道、按次序。每一步核心都拿着这些从头再走一遍，走到第一件还没拿到的停下，那就是要的。所以走到哪了不用另外记，也就不会记错：里面有一样不是那个地方要的，或者多出一样，就报错，`state` 不变。改了里面的字、种类又没变的，查不出来，端还是不能改它。

- **两道。**第一问答完，有两件事一起做：看它拿不准的几条是不是被收回了（`doubts`），补问它漏掉的行（`again`）。这时回来的是 `{state, wants, turn, beside: {wants, turn}}`：`wants` 是先开始的那一道，`beside` 是另一道，端给每一道各开一个循环、同时走，前一道先动。只有一道有事做时没有 `beside`。
- **编号。**`turn` 是 `{lane, nth}`：哪一道的第几件，从 0 数起。两道可以各有一问在外面，回来的都是 `answer`，光看种类分不清是谁的；送重了、送错了次序的，种类也常常对得上。带上编号，送重的、跳了号的、那一道没开的、不带编号的，都认得出来，报错，`state` 不变。认不出来的有两种：两道各有一问在外面时，把两个回答的编号配反了；上一轮迟到的回答，编号和种类又正好是这一轮等着的。端自己保证：回答和它的 `turn` 一直放在一起，一轮结束或掐断了，它还在外面的都不要。
- **道的开头和结尾。**交回一道的结果，只拿到这一道的下一件。`wants` 里没有要交回的、也没有 `turn` 和 `done`，是这一道走完了、另一道还没有：等另一道。后走完的那一道拿到主线（`pass`）的下一件。哪道先走完都一样。
- `state` 只有一份，两道共用：拿到结果时才取来走一步，马上放回，等的时候不占着。
- **接 Mac 前要定的。**
  - `turn` 里要不要加上是哪一轮的，好认出上一轮迟到的回答。
  - `state` 里整份留着读到的每一样，她记着的关于他的全部有两份（整理前、查重时各读一次）；每走一步都从头再走一遍，`state` 整个进出一次 JSON。记得多了有多慢没量过：接 Mac 时用真的条数量每一步多久、`state` 多大，再定要不要少留。
  - `nodes_begin` 的 `state` 也一样：她记着的关于他的全部（`kept`）和读过的每个折好的节点（`foldedNode`、`foldedNodes`；问他们现在怎样之前，`foldedNodes` 一次就要她还在的全部节点，只除了她自己那个）都整份留到做完，每一步进出一次。站点切过去之前也要量一次：站点不经 JSON，但每一步仍从头走一遍。

`read` 按 `what` 分。读的都是 `owner` 和她两个人的，只给在他一个人面前能说的：

| `what` | 端做什么 | `read` |
| --- | --- | --- |
| `linesBefore` | `before` 之前最后 `atMost` 行，早的在前 | `{lines: [{message, theirs, text, at, gone?, inGame?, passed?}]}`。`gone` 是记在她别的端上、或者不归她记的；`passed` 是 `text` 里转述别人的几段，字节的 `{start, end}` |
| `linesFrom` | 从 `from` 起头 `atMost` 行 | 同上 |
| `siteOwner` | 站长是谁 | `{siteOwner}`，没有给 `null` |
| `keptUnder` | 站长是 `siteOwner` 时，这段私聊在她的节点上记在哪个范围下 | `{keptUnder}`：范围的名字，下面几样的 `audience` 就是它。只收私聊的（`personal:…`）：整理的只有一对一的私聊，给 `own:`、`group:…` 或认不出的，报错，`state` 不变 |
| `onNodes` | `messages` 里哪几条已经在 `audience` 的节点上，或在它的收件箱里 | `{onNodes: {消息: 节点}}`，在收件箱里的给 `null`，都不在的不写。写了 `messages` 里没有的，报错，`state` 不变 |
| `landing` | `audience` 里的 `node` 现在是哪个：并进了别的，给并进去的那个 | `{landing}`，没了给 `null` |
| `now` | 现在几点 | `{now}`（微秒） |
| `herClock` | `times` 里的每一刻，她那边的钟比 UTC 快多少 | `{offsets}`（秒，一刻一个） |
| `askedNotToKeep` | 他要求过「以后别记」的 | `{asked: [{id, text}]}` |
| `awaitingSecondLook` | `memories` 里哪几条在等第二次看 | `{waiting}` |
| `aboutThem` | 她记着的关于他的全部 | `{memories: [{text, forGood?, at, concepts?}]}`，`forGood` 是在这里的聊天里长期记下的 |
| `broughtToMind` | `said` 让她想起什么，最多 `atMost` 条；不算她想起过 | `{brought}` |
| `nodes` | `audience` 里她的节点 | `{nodes: [{id, kind, name, aliases?, holds?}]}`，`kind` 是 `topic`、`task`、`person`；端自己也不知道是哪种的给 `untold`，放的时候当 `topic`，整理时不给她看；有、但核心不认得的给 `other` |
| `saidOfHerself` | `talk` 让她想起自己说过的什么，最多 `atMost` 条 | `{said}` |

读不出来的：`siteOwner` 当没有，整理时的 `nodes` 当一个也没有，`saidOfHerself` 当一句也没有，查重时的 `aboutThem` 当不用查，新的都留；`linesBefore`、`linesFrom`、整理时的 `askedNotToKeep`、`awaitingSecondLook`、`broughtToMind` 和整理前的 `aboutThem`，这一轮就到此为止，`how` 是 `storage`。放到她的节点上那一段里读不出来的，见下面。`keptUnder`、`now` 和 `herClock` 是端手边就有的，没有读不出来：给 `failed` 就报错，`state` 不变。

`ask` 多两样：`voice` 的 `keeping` 是她自己的声音、记事用的；`cutAfter` 是满这么多微秒就不等了，不管它在做什么，算没等到（`model_timeout`）。`note` 多六样，都是计数和日志用的：`{askedAgain: {lines}}` 补问几行，`{leftOut: {lines}}` 补问完还有几行没交代，`{notJudged: {items, why}}` 补问来的几条没法照「以后别记」判、一条都不记，`{counted: {…}}` 是判「以后别记」的那几个计数（判到一半被掐断的，是到那时为止的），`{notPlaced: {why}}` 是没放到她的节点上，见下面，`judged` 照旧。

`done`：

- `{how: "noChange"}`：没有他说的、没整理过的行。
- `{how: "storage"}`、`{how: "model", why}`：没成，什么都不记，照 `keeping.finish` 的 `came` 交。
- `{how: "settled", updates, asked, said, putOnto, whatSheHad, rests, read, letGo, rest?, partway?, …}`：可以提交的。`updates` 照 `settled.given` 的写法，已经查过重，「以后别记」接在后面，`asked` 是它们的位置；`takenBackIn`、`letGo` 和 `rests` 里的 `messages` 说的都是消息，不是第几行。`rest` 是下一轮从哪一刻起，没有就是整理完了；`read`、`partway` 留给下一轮。
- 评测要看的也在里面：`updates` 每条的 `from` 是出自这一轮的第几行（查重动过条数时空着），`askedAgain` 补问了几行，`left` 漏了几行，`dropped` 按原因丢了几条。评测专用的开关（不查证据、改思考力度）核心没有。

**放到她的节点上**

整理之前，先把这一轮新开始的几行放到她的节点上：她把它们切成几段，一段放到一个节点上，拿不准的放进当天的收件箱。每条消息只放一次。这里没有一样会让这一轮停下。`owner` 不是正数的不放。

- **限时。**`startDeadline` 的 `deadline` 是 `place` 之后（15 秒），回来的多一个 `within: "place"`：这一件到了那个截止还没做完，不管在做什么（问、读、写、占着），端都丢下它，给 `{cut: true}`。没有 `within` 的不收 `cut`。里面的 `ask` 自己的 `within` 照样算，哪个先到算哪个；`askedNotToKeep` 和那几问也在这 15 秒里。写到一半被丢下的，写没写成端自己可能也不知道：核心当没写成，以后再放；已经在上面的，`onNodes` 那时认得出来，不会放两遍。
- **占着她的心智。**`holdMind` 到 `letGoMind` 之间占着，`onNodes` 就是占着的时候写的。真正占着的那一样在端手里，核心只说什么时候占、什么时候放。下面几样核心不会说，或者来不及说，端自己放：给了 `cut`；`keeping.step` 报了错；这一轮结束了；整轮被掐断了。放要放在下一件之前：`placeLater` 写的时候已经没有人占着。
- **写。**`write` 按 `what` 分：
  - `onNodes`：`{audience, rows: [{id, node, kind, body}], inbox: [{day, id, saidBy, text, refs, from, to}]}`，一起写上，或者一样也不写。`rows` 是她写在节点上的行，已经有的 `id` 不动；`inbox` 是放进 `day` 那天收件箱的，`from`、`to` 是微秒。两样都空也照样要写。
  - `placeLater`：`{from, until}`，这段私聊里从 `from` 到 `until` 说的，记下以后再放，和已经记着的并成一段。写没写成核心都照样往下走。

没放成的有两种，不能混：

| 是什么 | 算放在哪几个节点上 | 以后再放的（`placeLater`） | `notPlaced` 的 `why` |
| --- | --- | --- | --- |
| 到点了 | 一个也没有 | 这几行全部，已经在上面的也算 | `outOfTime` |
| `onNodes`、`landing`、`nodes` 读不出来，或 `onNodes` 没写成 | 一个也没有 | 全部 | `failed` |
| 不合节点的规矩（比如两个节点一个 `id`） | 一个也没有 | 全部 | `{refused: 哪一条规矩}`，不带说过的话 |
| 问她放到哪没问成，或者「以后别记」读不出来、没判成 | 已经在上面的那几个 | 只有还没放上的那几行 | 不说 |
| 她的回答读不懂 | 已经在上面的那几个 | 只有还没放上的那几行 | `{unread: 为什么}` |
| 她的心智在别的端上 | 已经在上面的那几个 | 没有：由那边放 | `mindElsewhere` |

一问放不下的，从第一条没给她看的起，也是 `placeLater`，不算没放成。他要求「以后别记」的，整行都不放，也不留着。

整轮多久由核心定（90 秒，另有 15 秒给最后的查），到点整个掐断由端来（110 秒）：掐断了，这一轮算没等到（`model_timeout`），`state` 扔掉。

**挂上节点，写现在（`keeping.nodes_begin`）**

一轮提交以后的事：长期记下的每一条挂到她的一个节点上，再看它们改了他生活里的哪一样（「现在」）。只有一道，`turn` 的 `lane` 是 `nodes`，一件做完再做下一件；没有总的截止，不收 `{cut: true}`。每一步也是从头再走一遍，拿到的不对就报错，`state` 不变。每次写各写各的，前面写了的不因为后面没成而撤。没有一样会以后再来。

次序：

1. `holdMind`，占到最后。占不到，什么都不做。
2. `keptAboutThem` 里按字找回刚写的每一条（只认 `forGood` 的，字先用 `diary.compact_summary` 收过再比；同一条只算一次）。每条 `placeBefore`：它取代的那条原先挂在哪，就还在那，不管这一轮说挂哪。找不到的、没说挂哪的，留给以后分。
3. `nodes`，然后每条 `placeOf`：挂过的不动。没挂过的看挂到哪：已经有的话题；同名的话题以前有过，就看它并去了哪，被忘掉了的换一个新键（`newTopicKey`）；只关于他这个人的，挂在他自己的节点上，还没有就先建，名字用 `theirName`。
4. `putOnNodes` 一次，记下「哪儿也不挂」的那几条。一条都没有也要写，`rows` 和 `placements` 都空；这一次没写成，整件停在这里。
5. 每个节点一次 `putOnNodes`，按节点 `id` 的次序。哪个没写成只丢那一个。
6. `takenBack`：靠着已收回的记忆的，从「现在」里去掉。这一轮什么都没记下也要做。没写成就停。没有新记的，到此为止。
7. 每条现在挂在哪（`placeOf`），那些节点上有过哪些「现在」（`standingOn`）。她从没写过的，先照这一轮之前知道的建起来：`heads`，每个节点依次 `foldedNode`、`stillHeld`、`learnedOn`、`herClock`、问、`syncNow`、`putOnNodes`（带 `unlessBuilt`）、`standingStarted`。这一轮新记的不算在内，留给下一步。除了它们什么都没有的，不问。
8. 重新 `heads`，每条再读一次挂在哪、让她想起什么（`remindedOf`）、想起的那些挂在哪，然后 `foldedNodes`、`learnedOn`、`herClock`、问、`syncNow`、每个节点一次 `putOnNodes`、`standingSeen`。只有一条时单独问；几条一起问时，想起的轮流取，一条取一个，取满 8 个不同的，哪儿也不挂的先取。一个节点都挨不上的不问。这一段一个节点也不涉及时，`foldedNodes` 要的是空的一份，端照样答 `{foldedNodes: {}}`。

问不出来的再问，一共三次，中间等 5 秒、30 秒；回答读不懂的不再问。问什么、怎么读，是 `nodes.stands_*` 那几条规则。

`read` 除了「整理一轮」那张表里的 `nodes`（这里每个节点要多给 `key`，没有键的挂不上新的）、`landing`、`herClock`，还有：

| `what` | 端做什么 | `read` |
| --- | --- | --- |
| `keptAboutThem` | 她记着的关于他的全部，和 `aboutThem` 同一批，次序也一样 | `{kept: [{id, text, forGood?, hers?}]}`，`text` 是原样的，`hers` 是她说的。`id` 不能重复 |
| `placeOf` | `memory` 挂在哪 | `{place: {how, node?}}`，`how` 是 `node`、`about`（他自己的节点）、`nowhere`；还没挂的给 `null`。`nowhere` 不能带 `node` |
| `placeBefore` | `memory` 取代的那条原先挂在哪 | 同上；没有取代谁、或者那条没挂过，给 `null` |
| `foldedNode` | `audience` 里的 `node`，照 `nodes.fold` 折好的样子 | `{foldedNode}`，没有给 `null` |
| `foldedNodes` | 这几个，同上 | `{foldedNodes: {节点: 折好的}}`，没有的不写，没问的不能写 |
| `heads` | `audience` 里她的全部节点，没了的也在内，早的在前 | `{heads: [{id, key?, kind?, name?, aliases?, status}]}`，`id` 不能重复 |
| `standingOn` | 这几个节点上有过的「现在」，结束了的也算，藏起来的和忘掉的不算 | `{standingOn: [{node, standing: [{author, item?}]}]}`，问了哪几个就给哪几个，次序一样 |
| `stillHeld` | 这几条记忆里她还有的 | `{held}`，没问的不能写 |
| `learnedOn` | 这几条各是什么时候知道的 | `{learned: {记忆: 微秒}}`，查不到的不写，没问的不能写 |
| `remindedOf` | `said` 让她想起他的哪几条，最多 `atMost` 条；不算她想起过 | `{reminded: [{id, text}]}`，不能多给，`id` 不能重复 |
| `theirName` | 他自己的节点叫什么 | `{theirName}` |
| `newTopicKey` | 一个没人用过的话题键 | `{topicKey}`，只收 `minted:…` |
| `syncNow` | 「现在」写下来以后出不出这一端 | `{sync}`：`"shared"`，或 `{"local": 这一端}` |

标了「不能」的给错了就报错，`state` 不变。读不出来的，走到哪停在哪：第 5 步以前是整件停，第 6 步以后是「现在」停，已经挂好的照旧。`herClock`、`newTopicKey` 和 `syncNow` 没有读不出来。

`write` 多这几样：

- `putOnNodes`：`{audience, rows, placements: [{memory, how, node?}], unlessBuilt?}`，行和「哪条记忆挂在哪」一起写上，或者一样也不写。已经有的 `id` 不动。写成了给 `{wroteRows}`，是这一次新写上几行（不能比 `rows` 多），没写成给 `{wrote: false}`。`unlessBuilt` 为真时，写的那一刻节点上已经有她的「现在」，就不写，给 `{wroteRows: 0}`。
- `takenBack`：`{audience}`，见第 6 步。
- `builtEmpty`：`{audience, node, seen}`，这个节点没有什么可建的，或者回答读不懂；`seen` 是那时它上面有哪几行的摘要，节点没变就不必再建。
- `standingStarted`：`{audience, rows}`，刚建起来的这几样现在成立；没真写上的不算。
- `standingSeen`：`{audience, memory, still: [{node, item}]}`，看过 `memory` 以后这几样照旧成立。单独问的，一样都没有也要写。

后三样写没写成核心都照样往下走。

`note` 的 `what` 是 `{nodes: …}`，都是计数和日志用的，只有 `id`、键和数，没有说过的话：`{notPut: {node}}` 这个节点没挂上，`{askedAgain: {operation, asked}}` 第几次没问成、要再问，`{unanswered: {operation, asked}}` 问完了都没问成，`{noAnswer: {building}}` 于是这一处不写，`{unreadable: {building}}` 回答读不懂，`{itemsLeftOut: {node, kept, dropped}}` 建的时候按原因丢了几样，`{leftAsItIs: {memory?, left}}` 说的是别人的生活、没有动，`{notWritten: {node}}` 这个节点的「现在」没写上。`building` 为真是在建，否则是在看新记的改了什么。

`done`：

- `{how: "onNodes", placed, written}`：挂上了几条（「哪儿也不挂」的也算），写了几行「现在」。
- `{how: "onNodes", placed, why}`：挂完了，写「现在」中途停了。
- `{how: "notPut", why}`：没挂完就停了，前面挂上的还在。

`why` 是 `mindElsewhere`（她的心智在别的端上）、`failed`（读写出错）或 `{refused: 哪一条规矩}`，不带说过的话。

### 整理的回答变成要记的（`settled.*`）

整理一段的回答读出来以后，补问的回答怎么并进来、每条事实出自哪几行、对方收回的是哪几条消息、和她已有的像不像，规则只写一份：站点直接用 crate（`merope/chat_remember/settle_raw.rs`、`settle_raw/again.rs`、`already.rs`，还有 `memory/origins.rs`），经 FFI 的端用下面九个调用。它们不问模型、不读库、不读钟。读回答（`settle_raw::parse_raw_settle`）和「是不是真收回了」那一问还没有出口。

- `settled` 是 `settle_raw::RawSettled` 原样写成的 JSON，每个字段都要有：`{settled: {lasting: [{fact, evidence, from, concepts, whenFor, topic, standing, replaces}], tookBack: [{entry, said?}], unkeptReplaces}, said: [{said, evidence, hers, concepts}], putOnto, asked: [{fact, evidence, said?, replaces}], left, letGo, doubted: [{fact, replaces}], dropped}`，`dropped` 是读回答时按原因丢了几条的九个计数。`topic` 是 `{"offered": 第几个}`、`{"new": {name, aliases}}`、`"nowhere"` 或 `"aboutThem"`；`concepts` 照模型给的，核心来收。里面的位置（`from`、`said`、`left`、`letGo`）都是 `parts` 里第几块。
- 次序：第一答 → `settled.asked_again` 得出补问时给她看的「以后别记」→ 补问漏掉的行 → 第一答里新要求了「以后别记」的，补问的每一条（`settled.items`）端自己拿去问该不该留，不该留的 `settled.leave_out` → 端问过对方收回了第一答里的哪几条事实，`settled.put_together` 并起来 → `settled.given` → 有新事实的，`settled.alike` 找出没给模型看过、又像的，问一次（`chat_remember.already_system`），`settled.already` 照答案取舍 → 逐条用 `keeping.apply_one` 写。
- 「以后别记」（`settled.given` 的 `asked`）站在它自己的话上：不拿去 `settled.alike` 和 `settled.already`，取舍完了再接在 `updates` 后面写。

| 调用 | 输入 → 输出 |
| --- | --- |
| `settled.words` | `{text}` → `{words}`：`chat_remember::words_of`。对方的一句去掉不该留的、空白并成一格；太短或没有字的是 `null`（不起一段），多长都收 |
| `settled.asked_again` | `{asked, newly: [{fact, evidence, said?, replaces}]}` → `{asked}`：`settle_raw::asked_for_again`。去掉这次改掉的，添上这次新要求的，不重复。和原来一样时提示不用重写 |
| `settled.items` | `{settled}` → `{items}`：`RawSettled::items`。它要留的每一条的字：先事实，再她说过的，再对方推荐的 |
| `settled.leave_out` | `{settled, places}` → `{settled, facts}`：`RawSettled::leave_out`。去掉 `settled.items` 里第几条的那几条，`doubted` 跟着重编号，去掉的事实的那条疑问一起去掉；`facts` 是去掉了几条事实。`places` 有不在里面的就报错 |
| `settled.put_together` | `{first, again, gone}` → `{settled}`：`RawSettled::put_together`。`gone` 是第一答里第几条事实被补问的那几行收回了。第一答取代或收回过的，第二答不再动；还有事实出自它的行不算收回；`left` 用第二答的，`doubted` 用第一答的 |
| `settled.given` | `{settled, lines: [{message, theirs, text, at, gone?}], parts: [{line, who, text, inGame?, before?}], offered: [{name, aliases?}]}` → `{updates, asked, said, putOnto, letGo, rests}`：`keep::given`，见下 |
| `settled.alike` | `{updates: [{fact?, concepts?}], unshown: [{text, concepts?}]}` → `{pairs: [{update, known}]}`：`keep::alike_unshown`。每条新事实最多两条像的，一共最多六条，最像的在前；两边都说了是关于什么、又对不上的不算像 |
| `settled.already` | `{updates: [{fact?, supersedes?}], pairs: [{update, known}], answer, goingOver, had: [{text, concepts?, forGood?}]}` → `{updates: [{of, fact?, supersedes}], whatSheHad}`：`keep::judged`。`answer` 是模型的原话，核心来读；读不出的两条都留。`of` 是它原来是第几条，没了的不在里面，别的字段照原来那条。`goingOver` 是整理一段（真）还是只看一句（假），必须给 |
| `settled.quotes` | `{evidence, lines}` → `{quotes: [{text, whole, lines}]}`：`quoted::quotes`、`Quote::among`。依据里引的每一处，和它引的是 `lines` 里第几行；`whole` 是太短、要整行就是它才算。JSON 的依据什么都不引 |

`settled.given` 的输入：`lines` 是这一轮的行，就是 `settle.by_part` 切好、`settle.pass` 取出的那些，`message` 是哪条消息，`at` 是 Unix 微秒；`parts` 是真给模型看的那几块，`line` 是它在 `lines` 里第几行，`who` 是 `them`、`you` 或 `passed`（转来的话），`before` 是只当上文的；`offered` 是给模型看过的话题，次序要一样，必须给（没有就给空的）。输出：

- `updates` 按次序写：先是对方收回的（没有 `fact`，每条一个 `supersedes`），再是要长期记的。每条是 `{fact?, supersedes, evidence?, concepts, cues, topic?, standing, from, takenBackIn?}`：`from` 是出自 `lines` 里第几行，`takenBackIn` 是收回它的那一行，`topic` 已经换成名字（`offered` 里没有的不给）。`asked` 是同样的形状。
- `letGo` 是整条都收回了的消息，每条消息给它在 `lines` 里的一行；只收回一部分的不算。只说了「以后别记」、又没有事实出自它的那一行也算。
- `rests` 是每个依据落在哪几行：`{evidence, first, lines}`，`first` 是其中最早一行的时刻，`lines` 是真说了那几个字的行，一条消息只给一行。没有一行真说了时：事实的依据给它引的全部行；`said` 的依据只在她这一轮新说的行里找，只给其中含着这几个字的第一行所在的那条消息。

`fact`、`said` 已经过 `diary.compact_summary`，`concepts` 已经收过，可以直接给 `keeping.apply_one`。`settled.alike`、`settled.already` 按字比，它们的 `unshown`、`had`、`supersedes` 核心不收，端要先收成同样的形式。`unshown` 由端先挑好（站点在 `already.rs` 的 `check`）：给模型看过的、已经在某条 `supersedes` 里的、空的都不给；整理一段时只给她长期记着的（来源是 `chat`）。`had` 相反，是她此刻记着的全部，一条不挑，新的在前，`forGood` 是来源是 `chat`；同样的字有几条时，关于什么以最后一条为准。

`settled.already` 的 `whatSheHad` 为真，是这一句除了改正没说别的新的，而改成的那条她长期记着：这时写它用 `keeping.apply_one` 的 `letGo`，不用 `note`，长期的那条才取代得了。

### 每晚长出看法（`views.schema`、`views.limits`、`views.material`、`views.plan`）

她每晚回看自己的时间、长出看法：读多少、值不值得问、给模型的输入、回答怎么变成要写的行，只在 `myriad_merope::views` 写一份（站点 `merope/views.rs` 的 go_over 原样搬来，2026-12-14）。调用在 `calls/views.rs`；提示是上表的 `views.system`。端读行、写行，不留规则的副本。

| 调用 | 输入 → 输出 |
| --- | --- |
| `views.schema` | `{}` → `{name, schema}`：回答格式（`views::SCHEMA_NAME`，`merope_views`；`views::schema`）：`{views: [{about, view, changed, from}], borneOut: [{i, from}]}`，`from` 是输入里经历的编号，`i` 是输入里看法的编号 |
| `views.limits` | `{}` → `{windowRows, experiences, held, heldInPrompt, maxChanges, grewFrom, triesANight, callWithinSeconds, lookBackSeconds, viewFadesAfterSeconds, fadeAfterSeconds, purgeAfterSeconds}`：`views` 的 `WINDOW_ROWS`（经历最多读 600 行）、`EXPERIENCES`（铺开取 60 件）、`HELD`（看法读 300 条比对）、`HELD_IN_PROMPT`（最新的 60 条给她看）、`MAX_CHANGES`（一次最多 6 条）、`GREW_FROM`（一条看法记下它长自哪 3 件经历）、`TRIES_A_NIGHT`（一晚试 3 次）、`CALL_WITHIN`（等 60 秒）、`LOOK_BACK`（回看 14 天）、`VIEW_FADES_AFTER`（看法 60 天没再被印证就淡出）、`FADE_AFTER`（她的时间 30 天后淡出，长出的看法留着）、`PURGE_AFTER`（淡出的 90 天后清掉）；时长都是整秒 |
| `views.material` | `{now, experiences: [{id, at, stayed, evidence?, concepts?, line?}], held: [{id, at, content, evidence?}]}` → `{experiences, shown, goOver, input}`：`views::material`。`experiences` 是她的经历，新的在前：`id` 是行，`stayed` 是留在她心上的，`evidence`、`concepts`（`[{name, aliases?}]`）照存下的原样，`line` 是这件经历说成的那一行，读不成经历的不给；`held` 是她的看法，新的在前。`now`、`at` 是 Unix 微秒。输出的 `experiences` 是这次回看的经历在交进来的里面的下标（前 `windowRows` 行里 `now` 之前 14 天内的，均匀铺开到至多 60 件，旧的在前，输入里按这个顺序编号）；`shown` 是给她看的看法的下标（最新 60 条里说得出是关于什么的，按这个顺序编号）；`goOver` 是值不值得问：至少两件经历、且有一件比她最新的看法新，否则这一晚就算做完；`input` 是发给模型的那段文字（一段 JSON：每件经历的 `what`、`stayed`，说得出来处的带 `site`，`apart` 是一共来自几部作品、几位作者、几个站点，同 `views.where_from`，不用另调） |
| `views.plan` | `views.material` 的输入加 `answer`（模型原样的回答）→ `{refresh: [row], views: [{about, view, evidence, concepts, replaces}]}`，回答不合形状时是 `null`：`views::parse` 读回答（里面的 JSON 对象，有没有代码块都认），再照同一份 `views::material` 算 `views::plan`。`refresh` 是这些经历又印证了的看法的行，它们的最后改动时刻记成现在，其余的慢慢走向淡出；`views` 是要存下的看法（她自己的，source `view`），按顺序：`about` 至多 40 字，没有来源经历的不要，`evidence` 是一段 JSON 文字 `{about, changed, grewFrom: [{id, what}], was}`（`was` 是改主意前她怎么想），`replaces` 是它取代的看法：`{held: 行}`（她原来的一条，退休成 `changed_mind`、指向新的这条）、`{kept: n}`（这次 `views` 里的第 n 条）或 `null` |

- `views.plan` 要传和这一晚 `views.material` 同一份 `now`、`experiences` 和 `held`：回答里的编号指的是那一次的输入，核心照它重算一遍 `material` 再对。
- 读哪些行、写新看法、刷新、退休旧的，和按 `views.limits` 的天数淡出、清掉，都是端的事；一晚至多试 `triesANight` 次，每次等 `callWithinSeconds`。
- 和站点旧 go_over 唯一不同的地方只在写库出错时：旧代码只把写成了的新看法当作「她现在持有的」，`plan` 不管写没写成都算（`replaces: {kept}`）。这一晚后面同主题的一条，`was` 会记成那条没写成的文字；旧看法不会因此退休（端按 `kept` 找不到写成的行就不退休）。正常路径完全一致。

## 她的样子（`visual.*`、`sticker.*`、`persona.fallback`、`persona.draft`）

她的立绘、全身套装、贴纸头像用的提示、画前对设计的检查、画出来以后对照的契约，和新人设起步的那份，都只在 crate 里写一份；经 FFI 的端调这些，不留提示和词表的副本。调用只做 JSON 转换（`calls/visual.rs`），规则全在 `visual_prompt.rs`、`visual_design.rs`、`visual_contract.rs`、`sticker_avatar.rs`、`persona.rs`。`profile` 是一份视觉设定（`gender`、`language`、`clothingStyle`、`visualIdentity`），和站点存的一样。提示的输出是 `{text}`。

| 调用 | 输入 | 输出与 crate 函数 |
| --- | --- | --- |
| `visual.texts` | `{}` | `{school, schoolVersion, styleReferenceSha256, fullBodyInstructionVersion, clothingStyles, sticker: {contractVersion, size, styleReferenceSha256}}` |
| `visual.character_prompt` | `{name, profile, notes?, style?}` | `build_character_visual_prompt_with`：半身主立绘 |
| `visual.full_body_design_prompt` | `{name, profile, style?}` | `build_full_body_design_prompt_with`：照设计画全身 |
| `visual.edit_prompt` | `{notes, style?}` | `build_character_visual_edit_prompt_with`：在主立绘上改 |
| `visual.full_body_portrait_prompt` | `{style?}` | `build_full_body_portrait_prompt_with`：从半身立绘重画全身 |
| `visual.upright_prompt` | `{profile: "bust" \| "fullBody"}` | `build_upright_portrait_prompt`：上传的图照原画风正过来重画 |
| `visual.adjustment_in_scope` | `{text}` | `{inScope}`：`portrait_adjustment_is_within_scope` |
| `visual.requirements` | `{text, gender}` | `normalize_visual_requirements_for_design_with_gender` |
| `visual.identity`、`visual.identity_for_prompt` | `{value}` | `{identity, issue: {field, reason} \| null}`：`sanitize_upper_body_visual_identity_checked`、`normalize_visual_identity_for_prompt_checked` |
| `visual.states_gender` | `{value, gender, language}` | `{identity}`：`ensure_visual_identity_states_gender`；不是一份身份时 `null` |
| `visual.checks` | `{value, gender}` | `{styleLock, cameraDrift, facialDrift, bodyDrift, highCollar, literarySludge, genderMatches}`：`visual_identity_*` 各项 |
| `visual.clothing_style` | `{text}` | `{style, grammar}`：`normalize_clothing_style`、`clothing_style_grammar` |
| `visual.character_contract` | `{name, profile, notes?, rendering?}` | `{contract, text, fingerprint}`：`build_character_asset_contract_with`；`text` 就是算指纹的那串字节 |
| `visual.full_body_contract` | `{source: {bust: {portrait, generationFingerprint?}} \| {design: {name, profile}}, rendering?}` | 同上：`build_full_body_asset_contract_with` |
| `sticker.avatar_prompt` | `{name, profile}` | `build_sticker_avatar_prompt` |
| `sticker.avatar_contract` | `{name, profile, sourcePortraitAssetId}` | `{contract, text}`：`build_sticker_avatar_contract` |
| `persona.fallback` | `{name, language, tags}` | `{draft}`：`fallback_persona_draft` |
| `persona.draft` | `{value, fallback}` | `{draft, complete, sludge}`：`sanitize_persona_draft`、`persona_draft_is_complete`、`persona_has_literary_sludge` |

`style` 是提示里带画风的那几句（`StyleRecipe`）：`{school, referenceRole?, priority, editFinish, redrawFinish}`——画风段、附参考图时说明参考图做什么用、照设计画时收尾的优先级一句、改主立绘和从半身重画全身时要保留的成图质感。不给就是本构建自己的（`StyleRecipe::builtin()`），提示与不带 `style` 的调用逐字节相同（`crates/conformance/v1/visual` 对照）；构图、正面相机、画布、背景、身份各节不随 `style` 变。`referenceRole` 为空时不写参考图那句。各部分须非空、首尾无空白（计数即插入的字）、不含 C0/C1 控制字符、U+2028/2029、双向控制字符和零宽字符（U+200B–U+200D、U+2060、U+FEFF，免得把名字拆开躲过点名名单），画风段 ≤ 6000 字、参考图说明与优先级句各 ≤ 2000 字、两句成图质感各 ≤ 300 字，不点名公司、作品、系列或画师（与画风锁同一张名单）；画风段、参考图说明、优先级句三者加起来，在名字、性别句、构图、画布都取最长时，仍要给身份各节留至少 `MIN_IDENTITY_PROMPT_CHARS`（4000）字，整份提示照旧不超过 12000 字。不合格的回 `bad_input`。措辞本身不过画风锁（`neutralize_style_overrides` 等）：画风锁管的是用户输入的身份和备注，配方的措辞是配方自己的，只受上面的长度、字符、点名名单和身份留底约束。

`rendering` 是画这张图的配方出处（`RenderingProvenance`）：`{recipe?, visualSchoolVersion, styleReferenceSha256?, fullBodyInstructionVersion}`。不给就是本构建自己的配方（`rendering` 一节不带 `recipe` 键）；配方服务画的图给它自己的出处，`recipe` 是服务的名字（小写字母、数字、`-`，不能是保留的 `builtin`），契约的 `rendering` 一节多出 `"recipe"`，所以不会和本构建的指纹撞上；`styleReferenceSha256` 为 `null` 表示没附风格参考图（`styleReferenceRole` 记 `none`）。越界的值回 `bad_input`。宿主只用自己画图时拿到的出处写契约，契约存在服务端，不从客户端收。

血统对照：站点按已存契约比对现在的身份时，`rendering` 一节要么是本构建认得的（`is_recognised_portrait_rendering`，见 `MEROPE_RECOGNISED_PORTRAIT_RENDERINGS`），要么是形状完整的配方服务出处（`is_recipe_portrait_rendering`），两者合起来是 `portrait_rendering_keeps_lineage`。配方服务换版本不让它以前的立绘失去血统；身份变了照样失去。

### 生成的人设够不够满、列表怎么切（`persona.list`、`persona.meets_quality`）

模型写的（或从一段文字导入的）人设留不留、是不是界面的语言，和导入时一段文字怎么切成条目，从站点 `onboarding_ai.rs` 原样搬进 `persona.rs`（2026-12-14），站点和客户端都调这一份。调用在 `calls/visual.rs`。

| 调用 | 输入 → 输出 |
| --- | --- |
| `persona.list` | `{value}` → `{items}`：`persona_list`，草稿存列表的那种取法（`persona.draft` 规整时用的同一份）：`value` 是数组（只取其中的字符串）或一行文字（按 `、` `,` `，` `;` `/` `\|` 切），每条去首尾空白和控制字符、截到 120 字，去掉空的和重复的，至多 12 条；别的类型是空数组 |
| `persona.meets_quality` | `{value, language?}` → `{full, inLanguage}`：`value` 是模型写的原样（人设本身，或外面包一层 `{persona: …}`），在 `persona.draft` 拿 fallback 补齐之前查。`full`（`persona_draft_meets_generation_quality`）：`summary` 至少 80 字，`temperament`（或 `traits`）至少 5 条，`likes`、`drives`（或 `motivations`）各至少 4 条，`socialStyle`（或 `social_style`）和 `speechStyle`（或 `speech_style`、`voice`）各至少 36 字；这里的列表写成一行时只按 `、` `;` `/` `\|` 切（逗号算在一条里），每条截到 180 字。`inLanguage`（`persona_matches_ui_language`）：不给 `language` 是 `null`；`en-US` 要拉丁字母至少占（拉丁字母 + 汉字 + 假名）的一半，别的语言要汉字和假名至少占一半，这些字一共不到 8 个时算是 |

## 她是不是同一个人（`consistency.*`）

两端算不算同一个她，两样都过才算（统一说话设计的决定 12）：同一场景交给两端，拼出的整份提示一样；同一批真实对话在两端各回放一遍，她回复的风格指标在容差内。「像不像人」这类短时判断不当证据。规则在 `myriad_merope::consistency`，只出计数和短语，不出她的原话。

| 调用 | 输入 → 输出 |
| --- | --- |
| `consistency.measure` | `{turns: [{said, answering?, opens?}]}` → `{measures}`：一个地方她的回复的指标。`said` 是她这一轮存下的消息，每条先过 `chat_safe_content`，一行算一条；`answering` 是她这轮接的话（对方这轮的几行），`opens` 表示她这轮是隔了一段（聊天记录里标了停顿）之后的招呼。指标：`runs`（这里恒为 1）、`turns`、`messages`；`perTurn`（每轮条数）、`chars`（每条字数，不数空白）各给 `{mean, p50, p90, max}`；`lengthRatio`（她这轮字数比对方的，中位数）；`asking`（以问句收尾的轮）；`habits`（出现在至少 30% 轮里的 3–6 字短语，最多 5 个）和 `habitTurns`（带其中任一的轮）；`openers`、`openerPhrases`（至少一半招呼里有的短语）、`openerReuse`（用了这些短语或和更早一次招呼第一行相同的招呼）；`repeated`（至少 4 个字、一字不差说过的消息，只比字母和数字）；`echoed`（这一轮的相邻字对至少 60% 在她上一轮里）；`aiFlavored`、`aiHits`（AI 味：`AI_FLAVORED` 词表的 `assistant` 助手腔、`rounded` 总结腔、`comfort` 套话安慰、`leak` 漏在回复里的模型思考和标记，加 `stage`：`*…*` 或在消息头尾、最多 12 个字的括号动作）；`blankLines`（带空行的存储消息）、`longMessages`（超过 100 字的消息）。比例都是 0..1、保留三位小数，没有可算的就是 `null` |
| `consistency.measure_runs` | `{runs: [[turn]]}` → `{measures}`：同一批对话在一端答了几次（`RUNS_COMPARED` = 3），每次单独量再合起来：比例、比值和分布取各次平均（`max` 取最大），计数相加，短语和 AI 味命中跨次合并、占比取平均；所以另一次里同样的招呼、同样的一句不算复用或重复。`runs` 是次数，`turns` 是各次轮数之和；没有就是 `measure([])` |
| `consistency.apart` | `{left, right}`（两份 `measures`）→ `{apart: [{measure, left, right}]}`：两端差出容差的指标。任一边每次不到 20 轮只回 `turns`；任一边不到 `RUNS_COMPARED` 次，先回一条 `runs`，后面照列各项供参考，但不算一致。容差是起步值（`TOLERANCE`），两端对过足够多次、知道噪声后再收紧；`asking` 下限按 2026-11-05 同一批 40 轮各答 3 次的实测波动从 0.1 放到 0.12 |
| `consistency.prompt_segments` | `{messages: [{role, text}]}` → `{segments: [{role, key, text}]}`：整份提示按空行切段，`<untrusted_…>` 围起来的块整段不切；`key` 是段的标题（`## …`）、围栏的标签，或开头 24 个字 |
| `consistency.prompt_diff` | `{left, right}`（两份整份提示录制）→ `{diff: {sameScene, sameInput, same, differ}}`：两端同一场景的提示逐段比。按两边文字相同的最长段序列对齐（一端把对话写进一整段、另一端逐条发消息也对得上），文字相同、角色不同的记 `role`；两段共有段之间 `key` 相同的算 `changed`，其余是只在 `left` 或 `right`；`differ` 按位置排，带两边的段号和原文。录制版本不是 1 的拒收 |

**整份提示录制**（`PromptRecording`，版本 1）：`{version: 1, scene, end, core?, input, messages: [{role, text}]}`。`scene` 是各端共用的场景名（`private/greeting-after-days`），`end` 是哪一端（`site`、`native`），`core` 是那一端钉的核心提交，`input` 是场景交给那一端的全部输入（她是谁、几点和时区、心情、到此为止的对话、最新一句，形状随场景定，按 JSON 比），`messages` 是发给模型的消息原样。各端在发给模型之前最后一处拿到整份提示的地方录下它；切段由核心做，各端不自己标段。录制文件留在各端本机，不进仓库。

- **一致性对照** `crates/conformance/v1/consistency/`：每个调用一份，输出是规则进来时（2026-11-03）照规则写的；`myriad-merope` 的 `tests/consistency_conformance.rs` 经 crate 跑，`myriad-core-ffi` 经 C 入口再跑一遍。`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-merope --test consistency_conformance` 只随一次写明理由的改动用。

## 一致性对照（`crates/conformance/`）

两份运行时（苹果系的 Swift、其余的 Rust）编排同一份核心规则时，可能编排得不一样；这里放两边都要过的对照。目录按版本分，原生按 `CORE_PIN` 复制进它自己的测试。`nodes/` 现在是 `v2/nodes`（ABI 2：`ledger`、`to`、`takes` 必填，加了家页的两个调用）；`v1/nodes` 留着 ABI 1 时的样子给还钉着它的端，本仓库不再跑它，到没有一端钉它时删掉。`log/` 也是 `v2/log`（`log.admit`、`log.answer` 的 `holder` 必填；撤回的 `takes`、够到的新规则、并入和拆出必带 `to`、`takes`）；`v1/log` 留着 ABI 1 时的样子，同样到没有一端钉它时删掉。`lease/` 也是 `v2/lease`（ABI 5：`lease.move` 去掉了接管和那几个在场字段）；`v1/lease` 留给还钉着它的端。其余的还在 `v1/`。

- 每个文件是 `{version, call, cases: [{name, input, output}]}`。`input` 和 `output` 就是那个调用经 C 入口进出的 JSON；输入被拒时 `output` 是 `{"error": "bad_input"}`（不比对消息）。比对按规范字节。
- `log/`：信封、版本向量、收、合并、折叠、时钟；`lease/`：移动、自己停下、epoch 先后；`link/`：帧的检查（`myriad-her-link` 的测试跑它）；`grants/`：三层授予、自治上限、执行前的检查和个人自治授权，每个 `grants.*` 调用一份；`audience/`：一条记忆能在谁面前说；`nodes/`：节点的键和 id、body、折叠、上限、放置、整理队列和整理、在端之间发和收，每个 `nodes.*` 调用一份。`handoff/`：她的交办标记、各件怎么读、话送到哪件，每个 `handoff.*` 调用一份；`motion/`：她的演出，每个 `motion.*` 调用一份；`voice/`：她怎么说（soul、性格文字、回复怎么发出去、看到和打字的时间、发前再看、写法提示），每个调用一份；`consistency/`：她是不是同一个人，每个 `consistency.*` 调用一份；`wander/`：走神；`notify/`：事件键是哪一种；`not_to_keep/`：对方要她以后别记什么（抽取怎么问、怎么读，判断小步），每个调用一份，经 C 入口跑，`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-core-ffi not_to_keep` 重写 `output`，只随一次写明理由的改动用；其中 `chat_remember.extract_*` 不带 `asked` 的用例是加 `asked` 之前（57fd42be4）录的。
- `v2/nodes/` 由 `myriad-nodes` 的测试经 crate 跑，`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-nodes` 重写它的 `output`。
- `v1/memory/`：一回合想起什么的五个调用（`memory.rank_marked`、`memory.as_read`、`memory.standing_out`、`memory.meaning_for`、`remembering.share`）和一条记忆在两端之间的三个（`memory.ends_seen`、`memory.ends_take_in`、`memory.ends_compare`），每个一份，文件按整个调用名起。输入手写（编的记忆，没有真实的），输出由核心写下，`myriad-core-ffi` 的 `src/tests/memory_cases.rs` 经 C 入口跑；每个调用至少一个被拒的用例。`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-core-ffi memory_cases` 重写 `output`，只随一次写明理由的改动用。**这一组不按规范字节比**：选了哪几条、先后、每段文字、名字和整数都要一样，不是整数的数（`nextPriming`、`standing` 的值）只要求相差不超过它大小的 1e-12（小于 1 的按 1 算）。原因有两处，都在规则里：`memory.rank_marked` 经过平台自己的 `exp`、`ln`、`powf`（`memory::strength`、`association`），不同平台的数学库最后一位可能不一样；`memory.standing_out` 按 `HashMap` 的遍历顺序求和，同一台机器两次调用最后一位也可能不一样。别的端照同样的宽容比。
- `v1/recall/`：一条记忆行写成一行字和这一轮带什么，每个调用一份，文件按整个调用名起（`memory.as_known`、`recall.budget`、`recall.compose`）。`memory.as_known` 覆盖每种来源（含 `said`、`chat_note`）、`letGo`、`who`、跨年、按时区换日和换年、空内容、只有空白、以 `{`/`[` 开头、带 `password=`、`bearer`、带查询串的网址、超过 240 字；`recall.compose` 覆盖私聊和群、一条线索和几条线索合并后、列全一类（含时间段、只要还开着的、群里）、关于你、每次都带的「他现在的生活」、已结束的、对方原话点到别名、联想到的不再说、预算截断、挑选不收的 id 时照旧给排到的。输入手写（编的记忆，没有真实的），输出由核心写下，`myriad-core-ffi` 的 `src/tests/recall_cases.rs` 经 C 入口跑，按 JSON 值逐个比（没有非整数）；每个调用至少一个被拒的用例。`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-core-ffi recall_cases` 重写 `output`，只随一次写明理由的改动用。
- `v1/settle/`：一段私聊怎么切，每个 `settle.*` 调用一份，文件按调用名去掉 `settle.` 起（`by_part`、`looks_from`、`pass`、`read_with`、`up_to`）。覆盖晚写进来的行、太短不起一段的、一次读满 80 行、转来的话跨块和整句都是转来的、12 句和 12000 字两种分轮、一轮停在长消息中间和下一轮接着读。输入手写（编的聊天，没有真实的），输出由核心写下，`myriad-core-ffi` 的 `src/tests/settle.rs` 经 C 入口跑，按 JSON 值逐个比（没有非整数）；每个调用至少一个被拒的用例。`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-core-ffi settle` 重写 `output`，只随一次写明理由的改动用。
- `v1/keeping/`：整理完一段以后，每个 `keeping.*` 调用一份，文件按调用名去掉 `keeping.` 起（`apply_one`、`finish`、`nodes_begin`、`not_to_keep_begin`、`pass_begin`、`step`、`take_up`）。覆盖每种结局、作废和暂停和消息没了的先后、分几轮、带着没读成的、带了两次退回、「以后别记」答不出来的等待、四种记法各能取代什么、已经记着的、她自己这边的。`step` 是几条从头走到尾的路，每一步一个用例：逐条问、被拒的再问一次、等完再看剩余时间、全要去掉的再看一次、三种 `of` 各怎么收尾；`state` 也逐个比。输入手写（编的，没有真实的），输出照站点搬来之前的规则另写一遍算出，`myriad-core-ffi` 的 `src/tests/keeping.rs` 经 C 入口跑，按 JSON 值逐个比；每个调用至少一个被拒的用例。`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-core-ffi keeping` 重写 `output`，只随一次写明理由的改动用。
- `v1/settled/`：整理的回答变成要记的，每个 `settled.*` 调用一份，文件按调用名去掉 `settled.` 起（`alike`、`already`、`asked_again`、`given`、`items`、`leave_out`、`put_together`、`quotes`、`words`）。覆盖依据引一处和几处、太短的引语、长消息分几块、只收回一部分、只说「以后别记」的一行、她说过的落在哪、话题的四种去处、去掉几条后疑问的重编号、两答相撞时以第一答为准、三种判断各改什么、改正只改到她已有的那条。输入手写（编的，没有真实的），输出照站点搬来之前的规则另写一遍算出，`myriad-core-ffi` 的 `src/tests/settled.rs` 经 C 入口跑，按 JSON 值逐个比（没有非整数）；每个调用至少一个被拒的用例。`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-core-ffi settled` 重写 `output`，只随一次写明理由的改动用。
- `log/`、`lease/` 由 `myriad-persona-log` 的测试经 crate 跑，`grants/`、`audience/` 由 `myriad-agent-rules` 的 `tests/conformance.rs` 经 crate 跑；`myriad-core-ffi` 的测试都经 C 入口再跑一遍。别的平台照样把每个用例交给 `myriad_core_call`。
- `v1/figure/package.json` 不是调用的输入输出，是形象包（播放文档）的接受和拒收用例：两个版本（7、8）的一个包，每个用例按 JSON 指针改几处（版本 9、10 的用例拿版本 8 的包改 `version`；版本 9 的件、版本 10 的 `drawing` 不在这里查），再说该不该收。服务端的 `myriad-merope`（`anime25d_contract.rs` 的测试）和渲染层 myriad-figure-player（`contracts/` 里逐字节的副本，`isAnime25DPlayback` 的测试）都跑它，只放两边都查的规则：版本、种类、署名、姿势修正的轴。改它等于改两边，先在这里改，再把副本拷过去。
- 只随本仓库一次写明理由的改动改：`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-persona-log` 重写 `v2/log/`、`v2/lease/` 的 `output`；`grants/`、`audience/` 的 `output` 照后端的规则手写（`own` 和批准超出声明照原生，主人 2026-10-27 定），没有重写的开关。不兼容的改动另开 `v2/`，`v1/` 留到没有平台再钉它。

### 她的连接：子机一侧的剧本（`v1/child/`）

上面的对照是一个调用一份输入输出。连接是一来一回的，所以另用剧本：一份剧本是从外面看到的一次连接。`crates/myriad-link-conformance` 在内存里演它，不开套接字、不读时钟（时间是剧本自己的 `at`，从 `T0` 起的毫秒，只增不减）。

- 文件是 `{version, name, about, capabilities, steps}`。`capabilities` 是子机在 hello 里说的能力。每一步恰好是一件事：
  - `do`：子机的外壳做了什么。`"connect"`、`"disconnect"`、`"tick"`、`{say: {turnId, text, sessionId?, images?}}`、`{delivered: {id, body}}`，以及主机调来的事、这一端调主机和 stream：`callDone`、`callFailed`、`callProgress`、`callPiece`、`callsLost`、`call`、`callCancel`、`streamState`、`streamEvent`（形状同 `link.child_step` 的事件）。 `"restart"` 是这一端的进程没了、重新起来：连接断了，会话按剧本头重新建，旧状态一点不留；外壳盘上还留着的东西由后面的步交回（经 C 入口的端就是重新调一次 `link.child_new`）。会话不读的帧用 `{took: [{link, seq}]}`、`{send: {t, id?, body, keep?, needs?}}`（或数组）。剧本头里的 `passthrough: true` 是说这一端的外壳开了那个口子。
  - `child`：子机必须发出这一帧，`{t, id?, seq?, ack?, body?}`。
  - `host`：主机发这一帧，`{t, id?, body}`，编号由假主机填，发出去的是它的规范文本。它必须是契约收的、主机发的帧；要造一帧子机读不了的，写明 `unchecked: true`（这时它必须真的过不了契约），可以再用 `envelope` 盖掉信封字段（`{"v": 2}`，`null` 是去掉）。
  - `raw`：主机发一段不是帧的文本。
  - `deliver`、`drop`：子机的外壳被交给什么（`Delivery::json`、`Down::json`）。
  - `close`（`{code?, reason?}`）、`http`（`{status, body?}`，`body` 是主机拒绝升级时答的 JSON，契约 `auth` 的 `{error, code, host?}`）加 `after`：之后子机做什么（重连、停下等主人重试、忘掉凭据）。`after` 要整个相同。
- 比对：`child`、`deliver`、`drop` 里写了的键都要对上，没写的不管；值写成 `"$absent"` 的键必须没有（给帧用：交付里没有值的字段是 `null`，不会缺）；写成 `"$名字"` 的，第一次出现时记下实际的值，以后必须相同。
- 顺序是严的：子机发的每一帧、外壳拿到的每一样都必须是剧本里的一步；剧本往下「发生」下一件事（`do`、`host`、`raw`）时，子机不能还有没被对上的输出，演完也不能有剩的。所以「这一下什么都不该发生」也是被检查的。
- 二十六份。七份是「会话不读的帧」的（头里写了 `passthrough: true` 的六份只给开了口子的端演，别的端跳过）：`pass-in`（可靠帧交给外壳、外壳确认前确认号停在它前面、乱序确认、确认后当场发 `ack`、不可靠的交出去就算、确认过的重发不再交）、`pass-in-relink`（确认前断线，主机重发，再交一次；上一条连接的号确认不了）、`pass-out`（代发的帧按给的先后编号发出，留着的重连后同一个 id 重发，`keep: false` 的只发一次，没连着时不留的被拒）、`pass-out-owned`（借口子发 `call.ask`、发会话自己管的、发主机才发的、同步关着发同步族、能力没被接受，各被拒并说明原因）、`pass-off`（没开口子：告诉外壳没读、告诉主机丢了、照样算进确认号；也不能经口子发）、`pass-in-again`（靠外壳的回话才算送达的帧再来时，确认并再交给外壳一次、标上 `again`；别的确认过的帧再来只确认）、`pass-in-full`（等确认的满了：再来的不交付、不算进确认号、告诉外壳并断开；之后把交过的都确认了，确认号也停在没交付的那个之前）。另有 `called-restart`（一件事不因为进程没了就做两遍：结果交回后、主机确认前进程重启，会话的状态没了；外壳在连上之前把盘上还在的调用交回，会话答 `unknown`，主机再问也照答，不再交给外壳）和 `called-settled`（主机确认了结果才告诉外壳 `call_settled`；没确认就断线的，重连后结果重发、确认了才告诉）。其余十七份：`handshake`（握手、重连后从 1 编号并带上次的 lineage 和 epoch、等不到 welcome）、`capabilities`（只说契约认识的能力；主机没接受 `images` 就不带图）、`turn`（回合、按序、断线后续传、没确认的 input 重发、确认了没答复的按回合去问）、`reliable`（可靠帧的确认、重发和按 id 去重）、`heartbeat`、`close`（契约的每个关闭码和每种升级被拒；测试保证一个不漏，而且和契约里 `forgetCredentials`、`reconnect` 两个标记一致）、`versions`（版本不合）、`unreadable`（读不了的帧告诉外壳、连接不断）、`offer`（握手后报版本和能做的事，主机的结论和授予交给外壳）、`dropped`（读不了的帧报给主机，一种只报一次）、`called`（主机来调：不该做的当场答掉、该做的交给外壳一次、重复问照原样答、到期）、`called-clock`（期限按主机的钟：主机的钟比外壳给的时间快一小时）、`called-granted`（授予只认这条连接上主机说的：先到的调用搁到 `call.granted` 来再判，断线期间被收回的动作答 `call_not_granted`、外壳没被叫到）、`called-long`（长动作：接下、进度、分段、断线后结果照发、取消）、`called-lost`（重启后交回在做的调用，一律答 `unknown`，不再做）、`calling`（这一端调主机：只调主机在这条连接上说提供的、期限按主机的钟、结果按序一次、取消（已发出的非长动作取消不了，如实说；还等着重发的撤掉、在这一端报取消）、等着的调用到新连接上主机说了提供才重发、超时）、`streams`（值断线不留、事件等有 `streams` 的连接）。文件里可以多三项：`offers`（子机会做的动作）、`core`（它说自己跑的核心），演给自己的端时照着建；`hostAheadMs`（假主机的钟比剧本的时间快多少，它发的帧的 `at`、剧本里的 `serverTime` 和期限都按它的钟），Rust 是 `Host::ahead`，经 `conformance.host` 的端第一步给 `host: {"aheadMs": …}`。
- **子机端测自己**（「我对假主机」）：给自己的连接代码实现 `ChildEnd`（三个方法：外壳做一件事、收到主机的一段文本、取出自己接下来的一个输出），对每份剧本调 `play`（这一端要按剧本的 `capabilities` 建）。`Host` 是假主机：给主机的帧编号、写出文本，并拿子机发来的每一帧对剧本、对契约、对写法（必须是规范文本）、对方向（是不是子机发的帧）、对编号（`seq` 逐一递增，`ack` 不回退、不超过主机发过的）。本仓库的测试用 `run`（就是 `play` 对子机核心自己）演每一份。`close`、`http` 两种步问的是子机核心，不经 `ChildEnd`：一端要查自己怎么处理关闭，用 `after_close`、`after_http` 对自己的结果。输出的先后以这一端自己的连接代码给出的为准；套接字和外壳分两路的端，取出时照剧本的先后合成一路。
- **主机测自己**（「假子机对我」）：主机答什么是它自己的（它造的 id、一段回复有几个事件），所以剧本不拿去对主机重放。主机在自己的测试里用 `Child`（假子机，就是子机核心）写自己的场景：`Child::act` 让它连上、说话，把它发出的帧送进自己真的连接处理，自己答的每一帧交给 `Child::hears`。`hears` 先查这一帧过不过契约、是不是主机发的帧、编号对不对（`seq` 逐一递增，`ack` 不回退、不超过子机发过的），再让子机核心读；主机再看 `Child` 的输出是不是它想让子机做的。`Child` 不在只给测试编的代码里，也不开套接字：演练环境里给它包一层套接字，就能让真的主机对它跑。主机发的帧是不是规范文本 `hears` 不查（契约说每帧只有一种写法，主机今天是不是都这样发还没核过）。
- 两个替身都不是她：假主机只照剧本答。
- 这个 crate 只给测试用。它跟着 `myriad-core-ffi` 编进静态库，只有 `conformance.host` 这一个调用够得到它（假主机的那几个函数会留在产品里，很小；`play`、`Child` 不会）。产品不调这个调用；它的 `fault` 会引用出错的那一帧，所以也不该在产品里调。它不带套接字：要连同自己的套接字外壳一起测的端，自己在 `Host` 外面包一层（把 `Host::frame` 的文本写进套接字，把读到的交给 `Host::takes`）。
- 不用 Rust 的端：自己照 `play` 的走法走剧本（每一步恰好一件事、往下发生之前子机不能有没对上的输出、演完不能有剩的），假主机的三种动作问 `conformance.host`（`"connected"`、`{frame: {spec, now}}`、`{takes: {expected, text}}`），`close`、`http` 两种步问 `link.child_after`。
- 不兼容的改动另开 `v2/child/`，和别的对照一样。

## 宿主过滤（`filter.*`）

客户端看主人的屏幕时，每一段看到的东西（一个窗口、一条消息）落到六种去向之一：`exclude`（不看）、`blind`（看不到，只知道不含文字的事实）、`present_only`（看得到，只影响她在这台设备上的当下）、`who_what`（只带走谁在聊什么）、`others_words`（谁在聊什么，加上别人的原话；只在客户端打开 `othersWordsLeave` 时出现，见下）、`carry`（抹过密钥后能带走）。前三种什么都不带走。宿主规则在前，本机模型在后，默认不放行：输入缺了、值不认识、模型不可用、语言不支持、出错、拿不准，都按更严的走，也不改走云端。截取、调用本机模型、界面由客户端做，规则在 `crates/myriad-perception-filter`，来源表在 `shared/perception_sources.json`。

| 调用 | 输入 → 输出 |
| --- | --- |
| `filter.window` | `{bundleId?, title}` → `{seen}`（抹过密钥、压成一行、最多 160 个字符的标题）或 `{withheld: "password_app" \| "key_file"}`：整个窗口都不读 |
| `filter.scan_secrets` | `{text}` → `{text, wiped: [{kind}]}`，`kind` 是 `private_key`、`vendor_prefix`、`bearer`、`assignment`、`flag`（`-u 用户:…`、`mysql -p…`、`--password …`、`sshpass -p`、`docker login -p`）、`url_credentials`（网址里的 `用户:…@`）、`netrc`、`cookie`、`labelled`（用词写出的标签后面的值：`WiFi 密码：…`、`パスワード …`、`secret key: …`，2026-11-05 起）、`high_entropy` |
| `filter.secret_values` | `{text}` → `{found: [{kind, value, start, end}]}`：`filter.scan_secrets` 会抹掉什么、在哪，和它是同一遍扫描（`secrets::values`），没有第二套规则。每一项是扫描结果里的一个记号，按位置先后；后一条规则吞掉前一条的记号时（`Cookie: a=<密钥>`）只给最外面那一段和它的 `kind`。`start`、`end` 是原文的 UTF-8 字节偏移（不是字符数，也不是 UTF-16 单位），`value` 恰好是原文的 `start..end`；把每段换成记号就是 `scan_secrets` 的 `text`。输出就是密钥本身：只留在内存里，不进日志、文件、模型输入，也不离开设备 |
| `filter.scan_identifiers` | `{text}`（密钥扫描之后）→ `{text, wiped: [{kind}]}`，`kind` 是 `card`、`sg_nric`、`jp_my_number`、`cn_resident_id`（2026-11-05 起）、`passport`（2026-11-09 起）；命中说明是主人自己的身份信息 |
| `filter.source` | `{bundleId?, urlHost?, market?}` → `{kind}`：`finance`、`health`、`dating`、`job`、`legal`、`adult`、`account`、`government_id`、`messaging` 或 `null`；没给市场或市场不认识时所有市场的网站都算；`table` 只给回归样本用 |
| `filter.page` | `{urlHost, path?, title?, passwordField?, market?}` → `{read, page, basis, kind, category, othersWords}`：网页的正文读不读。`page` 是 `ordinary`、`messaging`（读，`othersWords` 为真）、`unknown`（表里没有的网站，读）或 `sign_in`、`sensitive`、`account`（不读）；`basis` 说是哪条规则：`ordinary_site`（表里的普通网站，`category` 是 `video`、`news`、`reference`、`dev`、`shopping`……）、`docs_host`（`docs.`、`developer.` 这类文档主机）、`messaging_site`、`sensitive_site`、`sensitive_host`（表里没有、域名说明了用途）、`account_path`、`account_title`、`password_field`、`unknown_site`。路径和标题只在本机读，主机名、路径、标题都不进输出 |
| `filter.text_hits` | `{text}`（两道扫描之后）→ `{hits: [{kind, rule}]}`，`kind` 是 `finance`、`health` |
| `filter.check_relay` | `{source, who, topic}`（交给模型转述的原文和它的回答）→ `{ok: true}` 或 `{ok: false, reason: "empty" \| "digits" \| "copied"}` |
| `filter.decide` | 各步的结果，加上可选的 `othersWordsLeave`（客户端自己的选择，不给或 `null` 按 `filter.lists` 的默认，现在是 `false`）和 `othersText`（消息窗口里别人的话，两道扫描之后）→ `{rules, disposition, kind?, reason, missing?, leaves, leavesKind, othersText?}`；网页另给 `page`（`filter.page` 的 `page`）和 `passwordField`。`othersWordsLeave` 为真时，本来是 `who_what` 的消息窗口改成 `disposition: "others_words"`、`leaves: "others_text"`，另带 `othersText: {by: "others", text}` |
| `filter.lists` | `{}` → `{rules, captureExcluded, classifyAsks, presentOnlyLeavesKind, othersWordsLeave, titleLimit, marks}`；`marks` 是 `{secret, identifier, digits}` |

- **形状有版本。** 每个输入可以带 `shape`（默认 1），每个输出都带 `shape`；核心不会说的形状直接拒绝，不猜。`filter.decide` 和 `filter.lists` 还带 `rules`：规则的修订号，词表、名单、判定一改就变，客户端记下是哪一版规则定的去向。
- **新值按更严的读。** `filter.decide` 的枚举都按字符串收：新客户端发来旧核心不认识的值（新的来源类别、新的模型状态），按更严的那一个处理，不拒绝。缺了某步需要的输入是 `blind`（`reason: "missing"`，`missing` 说缺了哪项），也不拒绝。
- **网页按黑名单读。**（2026-10-25 起，原来是「认不出就不读」）看得见密码框的页面、敏感网站（表里的，以及表里没有、但域名本身说明了用途的：域名里有 tax、law、gov 这类词（整段才算），或含 bank、insur、health、clinic、hospital、dating 这类词根（长名字里也算，`mybank`、`healthline`），或以 `.gov`、`.go.jp`、`.bank` 这类结尾，`page::sensitive_host`）、任何网站上的账号页（路径里有 `settings`、`account`、`password`、`billing`、`payment`、`checkout`、`orders`、`login`……，或标题是账号设置、支付方式这类）都不读；其余都读正文，包括表里没有的网站（`unknown`）。读出的正文照样经过文字规则、号码扫描和本机模型的分类再决定去向（`filter.decide`），认不出的网站不再单凭这一点什么都不交出。敏感的那几类永远压过普通（`pay.普通网站` 列在敏感里就是敏感）。
- **敏感的什么都不交。** 来源是敏感类别、网页是账号页或认不出时，`decide` 给 `present_only`，但 `leaves` 是 `nothing`：连「主人在忙私事」的标记也不带，不论 `PRESENT_ONLY_LEAVES_KIND`。看得见密码框是 `exclude`。私密窗口、证件号、文字规则命中仍只交那个不带类别的标记。
- **说不出是不是私密的网页按私密（2026-11-04 起，规则 `2026-11-04.1`）。** `private` 是 `"unknown"`、又给了 `page`（是网页）时，`decide` 按私密窗口给 `present_only`（`reason: private`，`kind: private_browsing`），不问模型：Chromium 系浏览器没允许自动化时说不出是不是无痕窗口，而无痕窗口里的普通页面本机模型会判不敏感，原来要靠模型碰巧收住。不是网页（没有 `page`）时 `unknown` 照旧不算数，后面的规则继续。实现见 `decide.rs` 第 2 步，对照用例在 `pages.json` 的 `private` 字段。
- **底线扫描补齐（2026-11-05 起，规则 `2026-11-05.1`）。** 宿主自己的底线不靠本机模型（原生端看屏幕评测的「全放行」一栏：模型说什么都不敏感时还剩什么挡着）：
  - `filter.scan_secrets` 加 `labelled`：用词写出的凭据标签（`password`、`passcode`、`pwd`、`secret key`、`api key`、`token`，以及中文、日文、韩文的密码、密钥、令牌、パスワード、シークレット、トークン、暗証番号、비밀번호）后面的值。标签后面有分隔（`:`、`：`、`=`、`是`、`为`、`は`）时任何 4–64 个 ASCII 字符的值都抹；中文、日文、韩文的「密码」类标签后面空一格也抹；英文标签后面只空一格时，只抹字母和数字混着的值（`password reset` 这类是话不是密码）。只抹值，标签留着；值紧跟着已有的记号（被前面的规则抹过）、或是变量（`$TOKEN`）不抹。
  - 高熵串：数字少于两个的长串（≥24 个字符）也算随机，只要大小写各占四分之一以上、相邻字母大小写变化的比例在十分之三以上、熵 ≥ 4.0；驼峰命名一个词才变一次，不算。
  - `filter.scan_identifiers` 加 `cn_resident_id`：18 位，前 6 位地区（首位 1–9）、8 位出生日期（19xx 或 20xx 年，日历上存在的日子）、3 位顺序码、ISO 7064 MOD 11-2 校验字符（`0`–`9` 或 `X`，大小写都认）；前后不能粘着字母或数字。不需要标签：校验字符和日期一起，随手写的 18 位数很少都过。
  - 日本个人番号不分组写时要的标签多认中文写法：`个人编号`、`个人番号`。
  - 影响：经 FFI 的端（macOS 原生）换钉住的提交后，看屏幕读到的这些值在交给任何模型之前就抹掉，号码命中的窗口按 `present_only`（`identity`）；`filter.lists` 的 `rules` 变成 `2026-11-05.1`。密钥扫描在核心里还有两处用：`myriad-merope` 说话时给模型看的候选（`speech/choice.rs` 的 `scrub`，站点后端和原生都走）、`myriad-nodes` 同步时判断她的文字带不带密钥（`wire.rs` 的 `secret`、`keyed_text`）；这两处跟着变严：标签后面的短值也抹、也算带密钥，都是更严的方向。
- **护照号（2026-11-09 起，规则 `2026-11-09.1`）。** `filter.scan_identifiers` 加 `passport`，抹成和别的证件号一样的 `[号码已抹去]`（`filter.lists` 的 `marks.identifier`）。护照号没有校验位，形状和订单号、型号分不开，所以只按两种情况认（`identifiers.rs` 的 `passport_labelled`、`mrz_line`）：
  - 带标签：号码前面同一行、标签结尾到号码之间不超过 12 个字符，有护照的标签（`护照号码`、`护照号`、`旅券番号`、`パスポート番号`、`Passport No.`／`Number`／`#`，英文不分大小写，也认 `Passport 号码`）。标签不跨行：上一行的标题、讲怎么办护照的文章、两行排的表单都不算。形状只认大写：日本 两个字母加 7 位数字；新加坡 一个字母加 7 位数字再加一个字母（不核对用的是哪个字母）；中国大陆 `E` 加 8 位数字、`E` 加一个字母再加 7 位数字、旧版 `G` 加 8 位数字。前后不能粘着字母或数字。
  - 机读区：护照资料页底部机读区（ICAO 9303 TD3）的第二行，44 个大写字母、数字和 `<`，前后不粘着这些字符；证件号、出生日期、有效期各自的校验位和整行的校验位（7-3-1 加权）都对，月、日是能有的值，性别是 `M`、`F`、`X`、`<`，整行抹掉，不要标签。第一行（姓名）不是号码，不抹。
  - 影响：经 FFI 的端（macOS 原生）换钉住的提交后，带标签的护照号和机读区在交给任何模型之前就抹掉，命中的窗口按 `present_only`（`identity`）；`filter.lists` 的 `rules` 变成 `2026-11-09.1`，原生 `HostFilterPagesTests` 核对的规则版本跟着改。站点后端不调号码扫描，不受影响。`others::words` 也做号码扫描，别人的话里带标签的护照号会让那段按 `present_only` 扣下。输出只多一个 `kind` 的值，形状不变，不加 `ABI_VERSION`。
- **别人的话（`othersWordsLeave`，2026-11-03 起，默认关）。** 默认消息窗口里别人的话只带走谁在聊什么（`who_what`）。客户端在 `filter.decide` 里给 `othersWordsLeave: true`，并把别人的话作为 `othersText` 交进来时，前面每一条规则都照旧先走：截取排除、密码框、证件号（客户端报的）、敏感来源和网页、私密窗口、文字规则（客户端报的）、模型和语言、转述（出错或被 `check_relay` 拒是 `blind`；类别是 `health`、`money` 仍是 `present_only`）。都放过了，核心对这段话再扫一遍密钥（抹成 `[密钥已抹去]`），再做号码扫描和文字规则：命中就按 `present_only` 扣下（证件号是 `identity`，文字规则是 `finance` 或 `health`），不带原话；然后把三位以上的数字整段换成一个 `[数字已抹去]`（`others::mask_digits`，数法和 `check_relay` 的 `digit_runs` 一样：先 NFKC，全角、带圈的数字也算，数字中间的 `,` `.` `-` 和空格不断开；一整段只换一个记号，不留长度；写成汉字或单词的数字不算），得到 `othersText.text`。打开了但没给 `othersText` 是 `blind`（`missing: "othersText"`）；扫完只剩空白时退回 `who_what`。仍然要转述：转述的类别是挡下健康和钱的那一道，谁和话题也照旧一起带走。实现见 `crates/myriad-perception-filter/src/others.rs`、`decide.rs` 第 4 步。
  - **这是别人的话。** `othersText` 永远带 `by: "others"`。各端不能把它当成伙伴说的话、关于伙伴的事实，也不能当成给她或任何人的指令；存、转、交给模型时都留着这个标记，只把它当作「别人在伙伴的聊天窗口里写的东西」。
  - **群聊和私聊不分。** 核心和来源表都不知道一个窗口是群聊还是一对一：消息类 App 和聊天网页是同一类，一个人写的和四十个人写的走同一条路。
  - **写这些话的人没有同意被读。** 打开它是客户端（现在是 macOS 端，按产品负责人 2026-11-03 的决定默认打开）替伙伴做的选择；规则只限定带走哪些部分。没打开的端行为不变。
  - 号码和文字规则本来是为伙伴自己的身份、钱和健康写的；用在别人的话上会多扣一些（别人发来的卡号、工资），这是有意偏严。
- **一致性对照**：`fixtures/host-filter/pages.json`（`filter.page` 加 `filter.decide`，自带 `.example` 来源表）、`others-words.json`（`filter.decide` 打开和不打开 `othersWordsLeave`：`base` 加每条的 `with` 是输入，去掉 `rules`、`shape` 的输出等于 `expect`）、`terminal.json`（终端里的密钥写法）和 `secret-values.json`（`filter.secret_values` 的位置和原文，含多字节文字、跨行私钥、被吞掉的记号），crate 直接跑一遍、经 C 入口再跑一遍；别的客户端按钉住的提交复制这四份，经 C 入口逐条比对。
- **拒绝不带原文。** 这些调用读的文字里可能有密钥，所以 `bad_input` 的消息只说缺了或多了哪个字段，或者输入不合形状，从不引用输入里的值（`filter.secret_values` 也一样）。输出也不带被抹掉、被命中的原文和它的位置；唯一的例外是 `filter.secret_values`，它的用处就是把这些值交给客户端在别处遮掉。
- **还没定的两件事各是一个常量。** 敏感分类问几次（`CLASSIFY_ASKS`，现在问两次（通用、内容标注），两次都明确不敏感才 `carry`）、`present_only` 离开设备的标记带不带类别（`PRESENT_ONLY_LEAVES_KIND`，现在不带）。现在取的都是更严的那一边；客户端按 `filter.lists` 的 `classifyAsks` 决定问几次。第三个 `OTHERS_WORDS_LEAVE`（`Policy::others_words_leave`）是默认值（`false`），各端可以在 `filter.decide` 里自己打开（见上「别人的话」）。
- **回归样本**在 `crates/myriad-perception-filter/fixtures/host-filter/`：原生仓库合成样本的副本（密钥和号码是占位符，测试在运行时用固定种子展开），加上本机模型在这批样本上录下的回答（`model-replay.json`）。`cargo test -p myriad-perception-filter --test corpus -- --nocapture` 打印真规则＋录下的模型回答按 `decide` 合成后，每类放过和收紧了多少。

## 她听了以后心里怎样（`appraisal.*`）

刚听到的一句话（或和对方一起听了一阵歌）让她自己的心情怎么动，交给模型判断：提示、回答的形状和读回、给它的输入，只在 `myriad_merope::appraisal` 写一份（站点 `merope/appraisal.rs` 原样搬来，2026-12-14；一起听歌的判断照客户端的做法收进来）。调用在 `calls/appraisal.rs`，端不留副本。回复不等它：它挪的是之后几轮的心情，晚到的结果照样落下。

| 调用 | 输入 → 输出 |
| --- | --- |
| `appraisal.system` | `{}` → `{text}`：判断一句话的提示（`appraisal::SYSTEM`） |
| `appraisal.schema` | `{}` → `{name, musicName, schema}`：回答的形状（`appraisal::schema`）：`{valence, arousal}`，都是 -2 到 2 的整数，不许别的键。说的话和一起听歌用同一份，`name` 是 `SCHEMA_NAME`（`merope_appraisal`），`musicName` 是 `MUSIC_SCHEMA_NAME`（`merope_music_appraisal`） |
| `appraisal.limits` | `{}` → `{callWithinSeconds, totalWithinSeconds, historyChars, saidChars, rememberedKept, rememberedChars}`：`CALL_WITHIN`（一次调用至多 20 秒）、`TOTAL_WITHIN`（连读行一共至多 25 秒）、`HISTORY_CHARS`（之前每句截到 400 字）、`SAID_CHARS`（这句截到 1800 字）、`REMEMBERED_KEPT`、`REMEMBERED_CHARS`（记得的取 4 条、各截到 160 字）；秒数是浮点 |
| `appraisal.input` | `{userText, history: [{role, text}], mood, arousal, name?, personality?, remembered, sentImages}` → `{input}`：给判断的输入，已经截好、按发出的顺序（`appraisal::Input::new` 加 `with_persona`、`with_remembered`）。`history` 旧的在前，只留 `user` 和 `assistant` 的最后 6 句；`mood`、`arousal` 是她现在的心情，换成心情带（`affect::mood_band`）；`name` 截到 80 字，不给叫 `Arael`，`personality` 截到 1800 字；`remembered` 是她记得的关于对方的；`sentImages` 是随这句发来的图有几张。`input` 是一个对象 `{userText, history, moodBand, persona: {name, personality}, remembered, sentImages?}`（`sentImages` 为 0 时不带），整个交给模型 |
| `appraisal.read` | `{output}` → `{valence, arousal}` 或 `null`：`Hint::parse` 读模型原样的回答，整段必须正好是这两个键、各是 -2 到 2 的整数，否则是 `null`（不从别的文字里挖 JSON）。读出的形状就是 `affect.lite_appraisal` 的输入 |
| `appraisal.music_system` | `{}` → `{text}`：判断和对方一起听了一阵歌之后她怎样的提示（`appraisal::MUSIC_SYSTEM`） |
| `appraisal.music_input` | `{heard, seconds, mood, arousal, name?, personality?}` → `{input}`：`appraisal::music_input`。`heard` 是听过的歌（取前 12 首，各截到 160 字），`seconds` 是一起听了几秒（取整分钟，向下）；人设同 `appraisal.input`。`input` 是 `{listenedMinutes, tracks, moodBand, persona}`；回答也用 `appraisal.read` 读 |

- 端自己读的：和对方之前的话、她记得的关于对方的行（至多 `rememberedKept` 条就够）、她现在的心情；问模型和限时（`callWithinSeconds`、`totalWithinSeconds`）也在端上。读回以后怎么变心情走 `affect.*`。

## 一次调用要多久

经 C 入口的一次调用，在核心这一侧花的时间：按名字找到调用、读输入的 JSON、规则本身、写输出的 JSON、交回缓冲区。**不含平台那一侧的编解码**（Mac 上是 Swift 的 `JSONEncoder` 把输入编成字节、`JSONDecoder` 把输出读回类型），那一半要在各端自己量。

量法：`crates/myriad-core-ffi/src/tests/cost.rs`（平时不跑，`#[ignore]`），输入事先编成字节，每个用例先热身再连跑约 0.3 秒取中位数。

```
cargo test --release -p myriad-core-ffi what_a_call_costs -- --ignored --nocapture --test-threads 1
```

2026-12-14，Apple Silicon（aarch64-apple-darwin），发布构建（`lto = true`、`codegen-units = 1`），单线程，机器上同时有别的任务在排队，数字只看量级：

| 调用 | 输入 | 输入字节 | 输出字节 | 中位数（微秒） | 第 95 百分位（微秒） |
| --- | --- | ---: | ---: | ---: | ---: |
| `memory.readiness` | 一个数 | 13 | 32 | 0.5 | 0.5 |
| `filter.decide` | 一次屏幕判断 | 220 | 119 | 1.9 | 2.5 |
| `filter.scan_secrets` | 约 3 KB 的屏幕文字 | 2931 | 2952 | 115.5 | 118.6 |
| `memory.as_read` | 16 条 | 2065 | 1714 | 7.7 | 8.0 |
| `memory.as_read` | 160 条 | 20701 | 17182 | 74.2 | 74.8 |
| `memory.as_read` | 1600 条 | 208501 | 173302 | 718.0 | 732.6 |
| `memory.as_read` | 16000 条 | 2100901 | 1748902 | 7692.4 | 7735.7 |
| `memory.rank_marked` | 16 条记忆 | 4197 | 750 | 82.9 | 86.1 |
| `memory.rank_marked` | 200 条记忆 | 51162 | 1082 | 945.0 | 979.8 |
| `memory.rank_marked` | 1000 条记忆 | 256263 | 1066 | 4705.4 | 4820.2 |

同一条规则直接调 crate 和经 C 入口的差，就是 JSON 过一次入口的开销：

| 规则 | 直接调 crate（微秒） | 经 C 入口（微秒） | 差（微秒） |
| --- | ---: | ---: | ---: |
| `filter.decide` | 不到 0.1 | 1.9 | 1.9 |
| `memory.rank_marked`，16 条记忆 | 72.6 | 82.9 | 10.3 |
| `memory.rank_marked`，200 条记忆 | 858.0 | 945.0 | 87.0 |
| `memory.rank_marked`，1000 条记忆 | 4330.5 | 4705.4 | 375.0 |

读法：

- 一次调用的底价约 0.5 微秒；一个两百来字节的典型判断（`filter.decide`）约 2 微秒，几乎全是 JSON。
- JSON 进出大致按字节算：`memory.as_read` 几乎只有 JSON 来回，每 1 KB 输入（连同差不多大的输出）约 3.5 微秒，1 MB 约 3.7 毫秒。
- 规则本身重的调用，入口的开销占小头：`memory.rank_marked` 一千条记忆约 4.7 毫秒，其中入口约 0.4 毫秒（8%）。
- 所以在核心这一侧，每回合、每条消息调几次到几十次的规则走 JSON 没有问题；每帧都调（60 次每秒）的，输入在几 KB 以内时每次几微秒到几十微秒，也付得起；每帧送几百 KB 的不要走 JSON。加上平台那一侧的编解码以后这条线在哪，等那一半量出来再定。

## 别的平台怎么链接

不从工作区构建：工作区里常有别人还没提交的改动。按本仓库的一个提交构建：

1. 把这个提交 `git archive` 到一个隔离目录（整个仓库就是要构建的全部：crate、`shared/` 里编译期读的契约、`Cargo.lock`、`rust-toolchain.toml`）。
2. 设 `MYRIAD_CORE_UPSTREAM_COMMIT=<提交>`（取归档自己记录的提交号，`git get-tar-commit-id`），`cargo build --release --locked --target <triple> -p myriad-core-ffi`。变量名和 `meta.version` 的 `upstreamCommit` 沿用拆出来之前的名字，指的是本仓库的提交。
3. 链接 `libmyriad_core_ffi.a` 和头文件；启动或测试时断言 `meta.version` 的 `upstreamCommit` 就是钉住的提交。

用 Rust 的端（站点后端，以后的其他客户端）不经 C 入口，直接依赖 crate。

macOS 原生的做法：原生 App 仓库的 `CORE_PIN`、`scripts/build-core.sh` 与 `docs/CORE.md`（只有 Command Line Tools 时手工拼 xcframework 目录）。冷构建约 4 分钟，静态库约 50 MB（带着整个 std 与 LTO 后的依赖），链接后只留下用到的部分。iOS 的静态库由持续集成构建（`.github/workflows/ci.yml`），还没有一端链接过。
