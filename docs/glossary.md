# inklkunn — words the interface uses

**Status.** Drafted by the dev team with handoff 003 T2 (RFC 003 D-6). The English words of section 2 are
**in force** in the catalog (`crates/inklkunn-web/src/catalog/en.rs`); the Japanese words are **signed off by
the owner, 2026-11-19** (DR-7), the messages of 0.3.0, after the architect's final check; later messages are
reviewed at each release (the accessibility statement says so). The tests
`crates/inklkunn-web/tests/glossary.rs` and `tests/retired_words.rs` read this page: **change the words here and
in the catalog together**, and a message the catalog has that this page does not list fails the build.

**Rules (INC-3; planeter RFC 012 D-4, D-6).** Say what happened and what to do next. Prefer the reader's word
to the implementer's. No jargon without a one-line explanation the reader opens on demand (a native
`<details>`, never a tooltip). Short sentences, active voice, no idioms or metaphors that do not translate. The
same word for the same thing everywhere. Calm and respectful tone; never blame the reader. No gendered words.
A message is a whole sentence with named placeholders; two sentences are two messages. The product name
`inklkunn` and the name `prikk` are names, not jargon.

**Where the words come from.** *Reused from planeter* means the sibling project's owner-approved glossary
already fixed the word for the same concept, and inklkunn uses it so that a person who knows one knows the
other. *Named by the handoff* means handoff 003 fixes it. *Drafted* means the dev team proposes it and the
architect decides. Every Japanese word was a draft until the owner's sign-off of 2026-11-19 (section 4); **hard term** marks the ones
where a fluent reader's judgement matters most (a trust label, or a word with two usual translations).

**Case.** Standalone labels, headings, titles and links are in sentence case ("Skip to the main content").
Page titles follow one pattern: *the page · the product* ("Not found · inklkunn"); a page about a wiki will
read *the page · the wiki · the product*.

## 1. Concepts

*In use* says whether a message of the catalog uses the word now; the test holds the *yes* rows to it, in both
languages. The rows marked *not yet* are fixed in advance so that the pages that need them (handoff 003 T4 …
T6, RFC 004) take the word from here and do not choose their own.

| Concept | English | Japanese | In use | Why | Status |
|---|---|---|---|---|---|
| The whole web address that serves wikis | site | サイト | yes | "This site" says where a form must come from without naming a server or a product | Drafted |
| A named collection of pages with its own history (storage: one prikk repository) | wiki | Wiki | yes | The usual word, and the name of the thing the reader came for | Drafted · ja: hard term |
| One document of a wiki, found by its title | page | ページ | yes | The reader's word; never "file" or "article" | Named by the handoff |
| The name of a page, which is also its address | title | タイトル | yes | A page's title is its address (RFC 003 D-1); the storage path is never the address | Drafted |
| What a reader types in the browser to reach something | address | アドレス | yes | The plain word for what a not-found page asks the reader to check | Drafted |
| A named version of the whole wiki that readers can switch between (storage: a branch) | view | ビュー | yes | A wiki reader does not know "branch"; the default view is the one shown when none is named | Named by the handoff · ja: hard term |
| Everything that happened to a page, newest first | history | 履歴 | yes | The usual word | Reused from planeter |
| One recorded step in a wiki's history: work that was accepted and signed in (storage: a block) | change | 変更 | yes | One word for one thing; never "commit", "block" or "patch" | Reused from planeter · ja: hard term |
| Work someone puts forward for review before it becomes part of a page | proposal | 提案 | yes | "Change" is taken by the recorded step; one word for two things is the confusion this page exists to remove | Reused from planeter · ja: hard term |
| A proposal the wiki service has received and keeps: it is not part of the history yet | held for review | レビュー待ちで保持中 | yes | Says what is true and no more: the service holds the work, nothing is approved for merging. As a label: *Held for review* (RFC 002 D-6) | Named by the handoff · ja: hard term |
| A proposal that an authorized person took into the history | accepted | 受け入れ済み | yes | RFC 002 D-6, WEB-09; "approved" is a reviewer's opinion about one revision and means something else. As a label: *Accepted* | Drafted · ja: hard term |
| A proposal that an authorized person did not take into the history | declined | 見送り済み | yes | RFC 002 D-6, WEB-09; calm, assumes good faith, and the message beside it names the next step. As a label: *Declined* | Drafted · ja: hard term |
| A proposal that has not been sent for review; only its author sees it | draft | 下書き | yes | The usual word, and a respectable state (CM-9): it says that nothing has been asked of anyone. As a label: *Draft* | Drafted · ja: hard term |
| A proposal that was sent back to its proposer for a new revision | needs a revision | 修正が必要 | yes | Says what is true and what the next step is; it does not say the proposal was refused. As a label: *Needs a revision* | Drafted · ja: hard term |
| A proposal that its proposer took back | withdrawn | 取り下げ済み | yes | The proposer's own act, with a reason; calm, and the proposal is kept for the record. As a label: *Withdrawn* | Drafted · ja: hard term |
| A proposal that a later proposal replaced | superseded | 置き換え済み | yes | Says that something took its place, and the page names it. As a label: *Superseded* | Drafted · ja: hard term |
| A comment whose part is no longer in the proposal | orphaned | 孤立した | yes | The comment is kept with the text it was about; the word says only that nothing matches any more (COLL-5) | Drafted · ja: hard term |
| A page that other pages link to and that does not exist yet | wanted page | 未作成のページ | yes | Says what the reader can do about it: write it | Named by the handoff · ja: hard term |
| The label that prikk ran all of its checks on the wiki and found no problems | Verified | 検証済み | yes | A trust label: it never means more than the check found, and never appears without it | Reused from planeter · ja: hard term, trust label |
| The label that prikk checked and found problems | Verification failed | 検証に失敗 | yes | "Unverified" would read as "not checked" | Reused from planeter · ja: hard term, trust label |
| The label for a check that could not run | Could not be checked now | 現在は確認できません | yes | Separates "failed" from "could not check"; it claims nothing either way | Reused from planeter · ja: hard term, trust label |
| The label on a change that was signed into the history | Signed into the history | 署名して履歴に記録済み | yes | Plain for "sealed"; on a change page it must not read as "Verified" | Reused from planeter · ja: hard term, trust label |
| inklkunn itself, as the author of record of every change | the wiki service | Wiki サービス | yes | RFC 002 D-6, WEB-09: "signed by the wiki service on behalf of {proposer}, accepted by {acceptor}" says who signed and for whom, and never implies that a person signed cryptographically | Drafted · ja: hard term |
| A page title that sends the reader to another page | redirect | リダイレクト | yes | The usual word; the page says "redirected from {title}" | Drafted |
| Another title a page also answers to | alias | 別名 | yes | Plain | Drafted |
| An address that always shows a page as it was at one point in its history | permalink | 固定リンク | not yet | The usual word | Drafted |
| The pages that link to this page | backlinks | リンク元 | not yet | The usual word on wikis | Drafted |
| The page exactly as it is stored, as text | raw source | ソース | not yet | The reader's word; it is served from the separate content address | Drafted |
| Where a page's file is kept in the wiki's repository | storage path | 保存先のパス | not yet | Shown only beside the raw source and in the export, and labelled so; a title is the address (RFC 003 D-1) | Drafted |
| A translation no fluent reader has checked yet | preview | プレビュー版 | yes | Said wherever the language is offered, so nobody takes a draft for a finished translation (DR-7) | Drafted |
| The small file a browser keeps for a site | cookie | Cookie | yes | The usual word in both languages; the language choice is the only thing kept for a visitor who is not signed in | Drafted |
| Whoever looks after this installation | the person who runs this server | このサーバーの管理者 | yes | Operator vocabulary stays out of the pages | Reused from planeter |
| Whoever a visitor asks for an account or an invitation | the person who runs this wiki | この Wiki を運営している人 | yes | One term wherever the reader is told to ask for an account (corrections G9); "the person who runs this server" stays for faults of the installation | Drafted |
| A form a page offers to be filled in and sent | form | フォーム | yes | The plain word | Drafted |
| What the language choice is made on | language page | 言語のページ | yes | Names the page the refusal sends the reader to | Drafted |
| A page that no other page links to | orphan page | 孤立したページ | yes | The usual wiki word; the health list says what would resolve it | Drafted |
| A page that links to no other page | dead-end page | 行き止まりのページ | yes | The usual wiki word; the health list says what would resolve it | Drafted |
| The lists of what can be improved in a wiki | wiki health | Wiki の健全性 | yes | Names the lists as opportunities, never as faults (NAV-15) | Drafted |
| When this server first saw a change | first seen here | 初めて確認した日時 | yes | The history carries no time, so the only time shown is the server's own observation, named so it is never read as the time of the change | Drafted |
| What a person has so that what they do is theirs | account | アカウント | yes | One person, one account: it is never matched or linked by e-mail address (the sign-in handoff U2) | Drafted |
| Proving who you are to the server, and being let in | sign in | サインイン | yes | The usual word; never "log in" in one place and "sign in" in another | Drafted · ja: loanword |
| A browser that is signed in to an account | session | セッション | yes | The account page lists them so a person can end one; no other word for the same thing | Drafted · ja: loanword |
| A link made for one person to make their account | invitation | 招待 | yes | One-time and ending; the server's operator makes it (DR-11) | Drafted |
| A secret a program uses to act as an account, with a scope | API token | API トークン | yes | Shown once; it can do no more than its scope and the account's roles allow (RFC 002 D-1) | Drafted · ja: loanword |
| The service that vouches for who a person is, when the operator has set one up (OpenID Connect) | provider | プロバイダー | yes | Named by its host (`Sign in with accounts.example.org`) and otherwise just "the provider": a person who has one knows it; never "identity provider" or "SSO", which only an administrator says (the OpenID Connect handoff U3) | Drafted · ja: loanword |
| A statement a paragraph makes that someone has attached sources to or disagreed with | claim | 主張 | yes | RFC 005: only a paragraph someone made a claim has one; the page never says whether a claim is true or false, and a claim has no score | Drafted |
| Where a claim came from, as a person recorded how it bears on the claim | source | 出典 | yes | A source supports or challenges a claim and says how directly; the page never ranks sources | Drafted |
| A paragraph's own mark (`^id`) that names it through every rewording | anchor | アンカー | yes | RFC 005: a chain of changes followed through an anchor is exact; a paragraph without one is traced by matching its text, and the page says so | Drafted · ja: loanword |
| A proposal that changes claims and sources and no page: where a community status, a review date and an availability are set | curation proposal | キュレーション提案 | yes | The only way a community status changes (RFC 005 part 2 D-3): never by a count, a tally or a timer | Drafted · ja: loanword |
| What people say about one claim, apart from what is decided about it | discussion of this claim | この主張についての議論 | yes | RFC 005 part 2 D-11: an epistemic discussion with a label of its own, kept apart from the review of a proposal; it never changes a claim (a decision does, through a proposal people accept), and the page says so beside it | Drafted |
| A numbered revision of a proposal | revision | 修正版 | yes | The numbered noun is 修正版 ({number} 番, 修正版 {number}); the act stays 修正 (修正を求める, 修正が必要, 修正を送信). 版 alone stays a page's version; never リビジョン or 改訂 | Named by the architect's final check (M60) |
| A reviewer's decision to send a proposal back | ask for a revision | 修正を求める | yes | The same act as the state 修正が必要; never 変更を求める, because 変更 is the recorded step | Named by the architect's final check (M60) |
| Whoever reads a proposal and decides on it | reviewer | レビュアー | yes | Beside メンテナー; never レビュー担当者, because 担当者 suggests an assignment | Named by the architect's final check (M60) |
| The person who owns the inklkunn project, when the statement is about the project's own review | the owner of the inklkunn project | inklkunn プロジェクトのオーナー | yes | Said only of the project's own review (the accessibility statement's sentence about the Japanese review), never of a wiki or a server: those have この Wiki を運営している人 and このサーバーの管理者, and a bare オーナー names nobody a reader knows | Named by the architect's review of R-0 (C-1) |
| A claim's community status, in a sentence | accepted in this view | 受け入れられている | yes | The four statuses are 受け入れられている · 異論がある (compact label: 異論あり) · 未解決 · 未決定; in sentences この主張は受け入れられています / この主張には異論があります / この主張は未解決です / この主張はまだ決定されていません. Never 認められている (it reads as recognized as valid), 争われている (combative) or 決着していない; 受け入れ済み is the state of a proposal | Named by the architect's final check (M60) |
| A community status that people disagree about | contested | 異論がある | yes | States the epistemic fact calmly; never 争われ… | Named by the architect's final check (M60) |
| A community status nobody has settled | unresolved | 未解決 | yes | One of the four statuses above | Named by the architect's final check (M60) |
| A claim nobody has decided about | not decided | 未決定 | yes | One of the four statuses above | Named by the architect's final check (M60) |
| The field a curation proposal sets | community status | コミュニティでの扱い | yes | Two fields, two names: this one, and the claim's lifecycle field below; never コミュニティの状態 | Named by the architect's final check (M60) |
| The claim's lifecycle field | where it stands in its life | 主張の段階 | yes | The second of the two fields; never 扱いの段階 | Named by the architect's final check (M60) |
| A source speaks for a claim | supports | 裏付ける | yes | Directly: 直接裏付けている; in part: 一部を裏付けている; indirectly: 間接的に裏付けている; never 支持する | Named by the architect's final check (M60) |
| A source speaks against a claim | challenges | 異議を示す | yes | Directly: 直接異議を示している; in part: 一部に異議を示している; indirectly: 間接的に異議を示している; never 異議を唱え…, which makes the source a person | Named by the architect's final check (M60) |
| The record that a claim cites a source, and how | source link | 出典との結びつき | yes | On a wiki リンク reads as a hyperlink, and a reference is never a link; never 出典リンク | Named by the architect's final check (M60) |
| Whether a source can be had | whether it can be had | 入手できるかどうか | yes | Also 入手できる / 入手できない; the same field everywhere; never 利用できる… | Named by the architect's final check (M60) |
| A source kind: the first-hand source | primary | 一次資料 | yes | The short labels equal the form's: 一次資料 · 二次資料 · 観察の記録 · 計算の結果 · 本人の話 · その他; never 一次, 二次, 観察, 計算, 逸話 alone | Named by the architect's final check (M60) |
| A source kind: a source about first-hand sources | secondary | 二次資料 | yes | One of the source labels above | Named by the architect's final check (M60) |
| A source kind: a record of an observation | observational | 観察の記録 | yes | One of the source labels above; 観察 alone is a claim kind | Named by the architect's final check (M60) |
| A source kind: the result of a computation | computational | 計算の結果 | yes | One of the source labels above | Named by the architect's final check (M60) |
| A source kind: a person's account | anecdotal | 本人の話 | yes | One of the source labels above | Named by the architect's final check (M60) |
| A field the writer left unstated | not said | 未記入 | yes | One word wherever a kind or a stage was not said; never 示されていません | Named by the architect's final check (M60) |
| A link that leads back | back to | に戻る | yes | Written 提案に戻る, never へ戻る | Named by the architect's final check (M60) |
| Asking the reader to try again | try again | お試しください | yes | One expression for the request; never 試してください | Named by the architect's final check (M60) |
| Asking the reader to tell someone | tell | お知らせください | yes | One expression for the request; never 知らせてください or 伝えてください | Named by the architect's final check (M60) |
| The last time prikk checked the history | the last check | 前回の確認 | yes | Never 直前の確認, which overstates how fresh the check is | Named by the architect's final check (M60) |
| A key taken out of use | retirement | 廃止 | yes | A key is 廃止 (鍵の廃止), never 失効 (that is a token's); the work of changing keys is 鍵の更新作業, never 鍵の変更, because 変更 is the recorded step | Named by the architect's final check (M60) |
| What people say about a proposal | discussion | ディスカッション | yes | A proposal's discussion is ディスカッション; 議論 stays the discussion of a claim, so the two stay apart | Named by the architect's final check (M60) |
| A proposal that is still waiting, said in a sentence | still held for review | レビュー待ちで保持されたまま | yes | The hard term of the state, in a sentence; never レビュー待ちのまま | Named by the architect's final check (M60) |
| A part of a diff that was changed | changes near line | 変更箇所 | yes | Never 変更 alone for a place in a diff, because 変更 is the recorded step | Named by the architect's final check (M60) |
| What the reader has written into a form or a request | your change | 編集内容 | yes | The reader's own edit is 編集内容 or 内容, never 変更, for the same reason | Named by the architect's final check (M60) |
| What the linter offers | suggestions | 改善のヒント | yes | Never 改善の提案 or 提案, which is a proposal | Named by the architect's final check (M60) |
| The folder or archive of a wiki's pages, attachments and history that an import reads | bundle | バンドル | yes | The Portable Wiki Bundle of wiki-commons. It is not a backup of this server (it is read into a new wiki and never restored in place), not an *export* (the act of making one), and not a repository; never パッケージ or バックアップ | Ruled by the owner, 2026-11-27 (V-9) · ja: loanword |
| The file of fingerprints a bundle may carry, by which the import checks that its files are the ones that were written | checksums | チェックサム | yes | It shows that the files are the ones that were checked, **never who made them**: it is not a signature (署名); never ハッシュ値 or 署名 for it | Ruled by the owner, 2026-11-27 (V-9) · ja: loanword |
| The wiki a bundle was made from, as the bundle names it | the wiki it was imported from | インポート元 | yes | It is **not** a claim's source (出典, which says where a claim came from), not the raw source of a page (ソース) and not an account: a name of that wiki is text and is never linked to anyone here; never 出典, 取り込み元 or 元の Wiki alone | Ruled by the owner, 2026-11-27 (V-9) |
| The table of a wiki that says which website each short word before a link's title leads to | interwiki map | Wiki 間リンクの対応表 | yes | Said where the rules show it and the form edits it; a prefix of it is never a namespace of this wiki's titles, which is what the refusals say. Never *Wiki 間マップ* or *インターウィキ* | Ruled by the owner, 2026-11-27 |
| The short word before a link's title that leads the link to another website | prefix | 接頭辞 | yes | Said of one row of the interwiki map; the address beside it is where the link goes with the title put in. One word everywhere the map is shown or edited | Ruled by the owner, 2026-11-27 |
| A flag on a change: it came from an import | import | インポート | yes | Never 取り込み: 取り込む is accepting into the history | Named by the architect's final check (M60) |
| Proposals that have not been decided | open proposals | 進行中の提案 | yes | Never 未決の提案: 未決 is legal register | Named by the architect's final check (M60) |
| Who can see a draft | can see | 閲覧できます | yes | Never 見られます, which is ambiguous between passive and potential | Named by the architect's final check (M60) |
| The reassurance that a refused action did nothing | nothing was changed | 何も変更していません | yes | In a clause 何も変更しておらず; never 何も変更されていません | Named by the architect's final check (M60) |
| The program that opens pages | browser | ブラウザー | yes | With the long vowel mark | Named by the architect's final check (M60) |
| Another one of a kind | other | ほかの | yes | In hiragana, never 他の (その他 stays the label of a kind) | Named by the architect's final check (M60) |
| Something shown one time only | once | 1 回 | yes | Never 1 度 | Named by the architect's final check (M60) |
| What a page carries to say it needs work | mark | 印 | yes | The mark on a page, as proposed in the reader's list; never 示されている or 表示 for it | Named by the architect's final check (M60) |
| Redirects or replacements that lead back to themselves | circle | 循環 | yes | Never ぐるぐると回り続ける or 輪になっている | Named by the architect's final check (M60) |
| A change recorded under the wiki service's signature, as the subject of a sentence | is signed into the history | 署名されて履歴に記録 | yes | The change does not sign: 署名されて履歴に記録されます; never 署名して… for a change | Named by the architect's final check (M60) |
| Looking after what others wrote: the role that may do it, and the act | moderate | モデレーション | yes | The usual loanword; RFC 006 gives a role the act, and the rules of a wiki set which role. Said only of the role in the rules, never of a person's standing. **Where a reader first meets it, it says what it covers** (the owner, 2026-11-24): hiding content, restricting an account for a time, protecting a page; the policy page's label, the moderation form and the moderation log do | Reviewed by the owner (2026-11-24): loanword kept, with that clause |
| A page, or the pages below a title, that asks more of whoever accepts a change to it | protection | 保護 | yes | Said of the page and what it asks, never of a person: what a person cannot do for a time is another word. *By this wiki's rules* is この Wiki のルールによる保護 and a temporary one is 一時的な保護 | Drafted · ja: reviewed by the owner with the messages of the release (RFC 006 D-7) |
| What a person may do in one wiki, as a rung of the ladder | role | 役割 | yes | RFC 006's *rung* is the code's word; a reader is told *role*, never *rung*, *level* or *rank*, and a role is said with what gives it (a grant, or what the wiki gives everyone who signs in) | Drafted · ja: reviewed by the owner with the messages of the release |
| The role that reads, and follows what happens | observer | 閲覧者 | yes | The lowest role; a restriction holds a person to it | Drafted · ja: reviewed by the owner with the messages of the release |
| The role that asks and comments | questioner | 質問者 | yes | The second role | Drafted · ja: reviewed by the owner with the messages of the release |
| The role that proposes changes | contributor | コントリビューター | yes | The loanword, so that it stays apart from 投稿者, which says who posted a text (an anonymous contributor); both are *contributor* in English | Drafted · ja: loanword; reviewed by the owner with the messages of the release |
| The role that accepts proposals and moderates | maintainer | メンテナー | yes | Beside レビュアー; already the word of the pages that say who accepts | Drafted · ja: loanword; reviewed by the owner with the messages of the release |
| The role that looks after the wiki | admin | 管理者 | yes | An admin of a wiki; the person who runs the server is a different person and is called *the person who runs this server* | Drafted · ja: reviewed by the owner with the messages of the release |
| What holds a person to reading until a date, with a reason they are told | restriction | 制限 | yes | Said of a person (制限されている), never of a wiki (a wiki that only people who were granted a role can read is not *restricted* to a reader); an upper bound is 上限, so the two never meet | Drafted · ja: reviewed by the owner with the messages of the release |
| What a person writes to ask that a decision about them be looked at again, and the act of writing it | appeal | 申し立て | yes | RFC 006 D-9 (decision request 29). The person's own words against one decision, decided once by someone who did not take it; never *complaint* or *objection*, and never 異議 or 不服, which say more than the person asked | Drafted · ja: reviewed by the owner with the messages of the release |
| The link beside a decision that affects a person, which opens the form that appeals it | contest this | これに申し立てをする | yes | One link for every kind of decision the person may appeal; it is the act of the appeal, said as the person's own action (decision request 33) | Drafted · ja: reviewed by the owner with the messages of the release |
| An account that has been deleted, where a change or a comment of its own still names it | former member | 元メンバー | yes | A status and never a name: it is followed by the last characters of the account's id, and no display name may take that form (RFC 013 Q-5) | Drafted |

## 2. Messages

Each row is a catalog key. *English* and *Japanese* are the catalog texts, character for character, placeholders
`{like_this}` included (a counted message would be written `"one" / "other"`). Every catalog message has a row
and every row names a catalog message. *Where it appears* is for the translators and reviewers. A message has no
`|` in it, so the table can be read by the test.

| Key | Where it appears | English | Japanese |
|---|---|---|---|
| `layout.skip` | the first link of every page, shown when it has focus | "Skip to the main content" | "メインコンテンツへ移動" |
| `layout.language` | the name of the language buttons in the footer | "Language" | "言語" |
| `layout.footer` | the footer line of every page | "{product} version {version}" | "{product} バージョン {version}" |
| `title.language` | the title of the language page | "Language · {product}" | "言語 · {product}" |
| `language.heading` | the heading of the language page | "Language" | "言語" |
| `language.intro` | the sentence under the heading of the language page | "Choose the language in which pages are shown. Your choice is kept in a cookie on this device." | "ページを表示する言語を選んでください。選んだ言語は、この端末の Cookie に保存されます。" |
| `language.in_use` | beside the language now in use, on the language page | "In use now." | "現在使用中です。" |
| `language.preview_choice` | the button of a language that is still a preview; `{name}` is the language's name in itself | "{name} (preview)" | "{name}（プレビュー版）" |
| `language.preview_note` | beside a preview language, on the language page | "This translation is a preview. Fluent readers have not checked it yet, so some wording may be wrong." | "この翻訳はプレビュー版です。日本語に堪能な方による確認がまだ終わっていないため、不自然な表現が含まれている場合があります。" |
| `language.back` | the link back to the page the reader came from | "Go back to the page you were on" | "元のページに戻る" |
| `title.not_found` | the title of the not-found page | "Not found · {product}" | "見つかりません · {product}" |
| `not_found.heading` | the heading of the not-found page | "Not found" | "見つかりません" |
| `not_found.body` | the sentence of the not-found page; also the whole answer from the content address | "There is nothing to show at this address. Check the address for typing mistakes." | "このアドレスには表示できるものがありません。アドレスに入力ミスがないか確認してください。" |
| `title.language_refused` | the title of the page that says a language was not changed | "Language not changed · {product}" | "言語は変更されていません · {product}" |
| `language_refused.heading` | its heading | "The language was not changed" | "言語は変更されていません" |
| `language_refused.body` | its sentence | "The form did not name a language that is available, so nothing was changed. Choose a language on the language page." | "フォームで指定された言語は利用できないため、何も変更していません。言語のページで利用できる言語を選んでください。" |
| `language_refused.link` | its link, to the language page | "Go to the language page" | "言語のページへ移動" |
| `title.form_refused` | the title of the page that says a form from another site was refused | "Form not accepted · {product}" | "フォームを受け付けられませんでした · {product}" |
| `form_refused.heading` | its heading | "The form was not accepted" | "フォームを受け付けられませんでした" |
| `form_refused.body` | its sentence | "The form could not be confirmed as coming from a page of this site, so nothing was changed. Go back, reload the page and try again." | "フォームがこのサイトのページから送信されたものだと確認できなかったため、何も変更していません。前のページに戻り、ページを再読み込みしてからもう一度お試しください。" |
| `page.render_failed` | the plain answer when a page could not be drawn | "This page could not be shown. Try again in a little while. If it keeps happening, tell the person who runs this server." | "このページを表示できませんでした。しばらくしてから、もう一度お試しください。それでも解決しない場合は、このサーバーの管理者にお知らせください。" |
| `misdirected.body` | the plain answer to a request for an address this server does not serve | "This server does not serve pages at that address. Check the address you typed, or tell the person who runs this server." | "このサーバーは、そのアドレスのページを提供していません。入力したアドレスを確認するか、このサーバーの管理者にお知らせください。" |
| `wiki.nav` | the name of the navigation bar of a wiki's pages (a screen reader announces it) | "This wiki" | "この Wiki" |
| `wiki.nav_about` | a link in the navigation bar of a wiki's pages | "About this wiki" | "この Wiki について" |
| `wiki.nav_verification` | a link in the navigation bar of a wiki's pages | "Verification" | "検証" |
| `wiki.nav_wikis` | a link in the navigation bar of a wiki's pages, to the list of wikis | "All wikis" | "Wiki の一覧" |
| `wiki.view_in_use` | under the heading of a page read in a view other than the wiki's default; `{view}` is the view's name | "You are reading the view {view}." | "ビュー「{view}」を表示しています。" |
| `title.page` | the title of a page; `{page}` is the page's title, `{wiki}` the wiki's name | "{page} · {wiki} · {product}" | "{page} · {wiki} · {product}" |
| `page.redirected_from` | under the heading of a page the reader reached through a redirect; `{title}` is the title the reader asked for | "Redirected from {title}." | "「{title}」からリダイレクトされました。" |
| `page.alias_from` | under the heading of a page the reader reached by another title of it; `{title}` is that title | "{title} is another title of this page." | "「{title}」はこのページの別のタイトルです。" |
| `page.matched_loosely` | under the heading of a page whose title only nearly matches what the reader asked for; `{title}` is what was asked | "You asked for {title}. This is the page with the closest title." | "「{title}」が指定されました。タイトルが最も近いページを表示しています。" |
| `page.stale` | a notice above a page that is the last version the server has, shown when the newest could not be read | "This page may be out of date. The server could not ask for the newest version just now, so this is the last version it has." | "このページは古い可能性があります。今は最新版を取得できなかったため、サーバーが持っている最後の版を表示しています。" |
| `page.contents` | the name of the list of headings of a page | "On this page" | "このページの内容" |
| `page.license` | under a page; `{license}` is the license of the page, or of the wiki when the page names none | "License: {license}" | "ライセンス: {license}" |
| `missing.heading` | the heading of the page shown for a title no page has | "This page does not exist yet" | "このページはまだありません" |
| `missing.body` | its sentence; `{title}` is the title asked for, `{wiki}` the wiki's name | "No page in {wiki} has the title {title}." | "{wiki} に「{title}」というタイトルのページはありません。" |
| `missing.invite` | its second sentence, an invitation | "You can propose it. A proposal needs an account, and the page exists once someone who is allowed to takes the proposal into the history." | "このページを提案できます。提案にはアカウントが必要で、権限のある人が提案を履歴に取り込むと、ページができます。" |
| `ambiguous.heading` | the heading of the page that lists the pages a title could mean | "More than one page fits" | "該当するページが複数あります" |
| `ambiguous.body` | its sentence; `{title}` is the title asked for | "Several pages could be the one called {title}. Choose one." | "「{title}」に当たるページが複数あります。ひとつ選んでください。" |
| `redirect.heading` | the heading of the page shown for a redirect that leads nowhere | "This redirect does not lead to a page" | "このリダイレクトの先にはページがありません" |
| `redirect.dangling` | its sentence for a redirect to a title no page has; `{title}` is the redirecting page, `{target}` where it points | "The page {title} sends readers to {target}, and no page has that title." | "ページ「{title}」は「{target}」へリダイレクトしますが、そのタイトルのページはありません。" |
| `redirect.loop` | its sentence for redirects that go round in a circle; `{title}` is the page the chain began at | "The page {title} sends readers round in a circle." | "ページ「{title}」のリダイレクトは循環しています。" |
| `redirect.too_long` | its sentence for a chain of redirects that is too long; `{title}` is the page the chain began at | "The page {title} sends readers through too many other pages." | "ページ「{title}」のリダイレクトは、経由するページが多すぎます。" |
| `unreadable.heading` | the heading of the page shown for a page that exists and cannot be shown | "This page cannot be shown" | "このページは表示できません" |
| `unreadable.not_text` | its sentence when the page's file is not text | "The file of this page is not text that this site can read." | "このページのファイルは、このサイトが読み取れるテキストではありません。" |
| `unreadable.info` | its sentence when the information at the top of the page cannot be read | "The information at the top of this page cannot be read." | "このページの先頭にある情報の部分を読み取れません。" |
| `unreadable.info_long` | its sentence when that block is too long | "The information at the top of this page is too long." | "このページの先頭にある情報の部分が長すぎます。" |
| `unreadable.advice` | its last sentence | "The people who write this wiki can fix it." | "この Wiki を書いている人が直すことができます。" |
| `unavailable.heading` | the heading of the page shown when the page could not be read just now | "This page could not be read now" | "今はこのページを読み込めません" |
| `unavailable.body` | its sentence | "Try again in a little while. If it keeps happening, tell the person who runs this server." | "しばらくしてから、もう一度お試しください。それでも解決しない場合は、このサーバーの管理者にお知らせください。" |
| `unchecked.heading` | the heading of the page shown when the text of a page or of a file at a change cannot be checked yet (no hide is the reason: whose the text is has not been settled, so none of it is given and no tombstone is shown) | "This text cannot be checked yet" | "この本文はまだ確認できません" |
| `unchecked.body` | its sentence | "Try again in a little while." | "しばらくしてから、もう一度お試しください。" |
| `no_view.heading` | the heading of the page shown for a view the wiki does not have | "There is no such view" | "そのビューはありません" |
| `no_view.body` | its sentence; `{view}` is the name asked for | "This wiki has no view called {view}." | "この Wiki に「{view}」というビューはありません。" |
| `closed_view.heading` | the heading of the page shown for a view that was closed outside the wiki; nothing of the view is shown | "This view is closed" | "このビューは閉じられています" |
| `closed_view.body` | its sentence; `{view}` is the view's name | "The view {view} was closed outside the wiki, so its pages are not shown." | "ビュー「{view}」は Wiki を通さずに閉じられたため、ページは表示されません。" |
| `invalid_title.heading` | the heading of the page shown for a title that cannot name a page | "That title cannot name a page" | "そのタイトルはページの名前にできません" |
| `invalid_title.body` | its sentence | "A title cannot be empty, cannot have an empty part between slashes, and cannot be longer than the wiki can store." | "タイトルを空にすることはできません。スラッシュで区切った部分を空にすることも、Wiki が保存できる長さを超えることもできません。" |
| `assurance.verified` | the label of a wiki whose last check found nothing wrong | "Verified" | "検証済み" |
| `assurance.verification_failed` | the label of a wiki whose last check found a problem | "Verification failed" | "検証に失敗" |
| `assurance.could_not_be_checked_now` | the label of a wiki whose last check could not be completed, and of a page the server could not confirm | "Could not be checked now" | "現在は確認できません" |
| `assurance.not_checked_yet` | the label of a wiki that has never been checked | "Not checked yet" | "まだ確認されていません" |
| `badge.sentence` | under every page of a wiki; `{state}` is one of the four labels above, linked to the verification page | "Verification: {state}" | "検証: {state}" |
| `title.verification` | the title of the verification page | "Verification · {wiki} · {product}" | "検証 · {wiki} · {product}" |
| `verification.heading` | the heading of the verification page | "Verification" | "検証" |
| `explain.verification` | an explanation the reader opens on the verification page | "Verification asks prikk, the program that keeps this wiki's history, to check every part of that history and its signatures. “Verified” means the last check found nothing wrong. It does not mean the pages are correct." | "検証では、この Wiki の履歴を保管しているプログラム prikk に、履歴のすべてと署名を確認してもらいます。「検証済み」は、前回の確認で問題が見つからなかったという意味です。ページの内容が正しいという意味ではありません。" |
| `verification.explain_summary` | the label of the explanation above, closed | "What does this mean?" | "これはどういう意味ですか" |
| `verification.state_verified` | a sentence on the verification page | "The last check found nothing wrong." | "前回の確認では、問題は見つかりませんでした。" |
| `verification.state_failed` | a sentence on the verification page | "The last check found a problem with this wiki's history. The person who runs this server can look into it." | "前回の確認で、この Wiki の履歴に問題が見つかりました。このサーバーの管理者が調べることができます。" |
| `verification.state_could_not` | a sentence on the verification page | "The last check could not be completed. That says nothing about whether the history is sound." | "前回の確認は最後まで実行できませんでした。このことから、履歴に問題があるかどうかは分かりません。" |
| `verification.state_unknown` | a sentence on the verification page | "This wiki has not been checked yet." | "この Wiki はまだ確認されていません。" |
| `verification.checked_at` | a sentence on the verification page; `{when}` is a date and time in UTC | "Last checked: {when}." | "最終確認: {when}。" |
| `verification.check_now` | the button that starts a check | "Check now" | "今すぐ確認" |
| `verification.recent` | shown instead of a new check when one ran a moment ago | "A check ran a moment ago, so no new one was started. Wait a little before asking again." | "つい先ほど確認を実行したため、新しい確認は開始しませんでした。少し待ってからもう一度お試しください。" |
| `verification.found_heading` | the heading of what a check found | "What the check found" | "確認の結果" |
| `verification.found_intro` | above the list of parts of the check that did not come out well | "These parts of the check did not come out well:" | "確認のうち、次の部分で問題がありました:" |
| `verification.now_verified` | the result of a check just run | "The check you asked for found nothing wrong." | "いま実行した確認では、問題は見つかりませんでした。" |
| `verification.not_saved` | after a check whose result could not be saved | "The result could not be saved, so the label on the pages has not changed." | "結果を保存できなかったため、ページに表示されるラベルは変わっていません。" |
| `verification.busy` | the result of a check that could not start because the server was busy | "The server is busy with other work, so the check did not run. Try again in a little while." | "サーバーがほかの作業で混み合っているため、確認を実行できませんでした。しばらくしてから、もう一度お試しください。" |
| `verification.limit` | the result of a check that was stopped for want of time or memory | "The check needs more time or memory than this server is set up to give it. Tell the person who runs this server." | "この確認には、このサーバーに設定されている以上の時間またはメモリが必要です。このサーバーの管理者にお知らせください。" |
| `verification.unavailable` | the result of a check that could not be started | "The check could not be started. Tell the person who runs this server." | "確認を開始できませんでした。このサーバーの管理者にお知らせください。" |
| `verification.attempt_at` | on the verification page, when a check made after the last verdict could not be completed; `{when}` is a date and time in UTC | "A later check could not be completed ({when}). That says nothing about whether the history is sound, and the result above still stands." | "その後の確認は最後まで実行できませんでした（{when}）。履歴に問題があるかどうかについては何も分かっておらず、上の結果は変わりません。" |
| `verification.running` | shown instead of a new check when a check of this wiki is already running | "A check of this wiki is already running. Wait for it to finish, then look at this page again." | "この Wiki の確認はすでに実行中です。終わるまでお待ちになってから、このページをもう一度ご覧ください。" |
| `verification.explained_by_retirement` | on the verification page, under the result of a check that failed, when every failure is one a key retirement recorded (handoff 004, P2′); `{key}` is the retired maintainer key's id; the label stays "Verification failed" | "The only failures are those the retirement of key {key} recorded. That key was removed from this wiki's trust, so what it signed can no longer be checked; nothing else failed." | "確認に失敗した箇所は、鍵 {key} の廃止時に記録されたものだけです。その鍵はこの Wiki が信頼する鍵から外されたため、その鍵が署名した部分は確認できなくなっています。ほかに失敗はありません。" |
| `verification.received_history_not_verified` | on the result of a check that failed, under the label, when prikk's own verdict passes and the only thing that keeps the repository from being verified is history received from another wiki and signed by a key this wiki does not trust (prikk 0.60.0's `received_unadopted[]`); the label stays "Verification failed"; said with the result of the check that found it, never stored (T-7) | "Everything this check could examine is in order. But this wiki holds history received from another wiki, signed by a key this wiki does not trust, and that history cannot be checked. That is why the check is marked as failed." | "この確認で調べられた範囲に問題はありません。ただし、この Wiki には、ほかの Wiki から受け取った履歴のうち、この Wiki が信頼していない鍵で署名されたものがあり、その履歴は確認できません。そのため、この確認は失敗として記録されています。" |
| `title.about` | the title of a wiki's about page | "About {wiki} · {product}" | "{wiki} について · {product}" |
| `about.heading` | the heading of a wiki's about page | "About {wiki}" | "{wiki} について" |
| `about.license` | a sentence on the about page | "Unless a page says otherwise, the pages of this wiki are shared under the license {license}." | "ページに別の記載がない限り、この Wiki のページはライセンス {license} で共有されています。" |
| `about.view` | a sentence on the about page; `{view}` is the wiki's default view | "The view shown when none is named is {view}." | "ビューを指定しない場合に表示されるのは「{view}」です。" |
| `about.accessibility_heading` | the heading of the accessibility statement, on the about page | "Accessibility statement" | "アクセシビリティに関する声明" |
| `about.accessibility_tools` | the first sentence of the statement | "Automated tests check every kind of page on this site for one main heading, landmarks, a link that skips to the content, labels, text alternatives, language and direction, contrast in the light and dark schemes, visible keyboard focus and large enough targets." | "このサイトのすべての種類のページについて、自動テストが次の点を確認しています: メインの見出しが一つであること、ランドマーク、本文へ移動するリンク、ラベル、代替テキスト、言語と文字の方向、明るい配色と暗い配色でのコントラスト、キーボードフォーカスの表示、十分な大きさの操作対象。" |
| `about.accessibility_people` | the second sentence of the statement | "No person who uses assistive technology has tested this site yet. If something does not work for you, tell the person who runs this server." | "支援技術を使っている方による、このサイトの確認はまだ行われていません。うまく使えないところがあれば、このサーバーの管理者にお知らせください。" |
| `about.accessibility_languages` | the third sentence of the statement: what was reviewed, by whom and when, and when later messages are | "The Japanese translation was reviewed by the owner of the inklkunn project on 2026-11-19 (the messages of 0.3.0); messages added later are reviewed at each release." | "日本語訳は、2026-11-19 に inklkunn プロジェクトのオーナーが確認しました（0.3.0 時点のメッセージ）。それ以降に追加されたメッセージは、リリースごとに確認します。" |
| `title.wikis` | the title of the list of wikis | "Wikis · {product}" | "Wiki の一覧 · {product}" |
| `wikis.heading` | the heading of the list of wikis | "Wikis" | "Wiki の一覧" |
| `wikis.intro` | under that heading | "These are the wikis you can read here." | "ここで読める Wiki の一覧です。" |
| `wikis.none` | shown instead of the list when there is none | "There are no wikis you can read here yet." | "ここで読める Wiki はまだありません。" |
| `transclusion.from` | above the text of a page included in another; `{title}` is the included page's title | "From {title}" | "{title} から" |
| `transclusion.cycle` | in place of an included page that would include itself; `{chain}` is the pages in the circle | "Not included, it would include itself: {chain}" | "含めていません。自分自身を含むことになるためです: {chain}" |
| `transclusion.too_deep` | in place of an included page that is too deep; `{title}` is its title, `{limit}` the depth allowed | "Not included, deeper than {limit}: {title}" | "含めていません。{limit} 段より深くなるためです: {title}" |
| `transclusion.over_budget` | in place of an included page when a page has included as much as it may; `{title}` is its title | "Not included, a page includes only so much: {title}" | "含めていません。1 ページに含められる量には上限があります: {title}" |
| `title.method_not_allowed` | the title of the page shown when the address does not take that kind of request | "Not possible here · {product}" | "ここではできません · {product}" |
| `method_not_allowed.heading` | its heading | "That is not possible at this address" | "このアドレスではその操作はできません" |
| `method_not_allowed.body` | its sentence | "This address can be opened, but not used in that way. Go back and use the links on the page." | "このアドレスは開くことはできますが、その使い方はできません。前のページに戻って、ページ内のリンクをお使いください。" |
| `problem.not_found.title` | the API's problem detail `not-found`: the title | "Not found" | "見つかりません" |
| `problem.not_found.detail` | the API's problem detail `not-found`: the detail | "There is nothing to show at this address." | "このアドレスには表示できるものがありません。" |
| `problem.not_found.hint` | the API's problem detail `not-found`: the hint | "Check the address for typing mistakes." | "アドレスに入力ミスがないか確認してください。" |
| `problem.page_not_found.title` | the API's problem detail `page-not-found`: the title | "Page not found" | "ページが見つかりません" |
| `problem.page_not_found.detail` | the API's problem detail `page-not-found`: the detail | "The wiki has no page with this title." | "この Wiki には、このタイトルのページがありません。" |
| `problem.page_not_found.hint` | the API's problem detail `page-not-found`: the hint | "Check the title, or list the pages of the wiki to find it." | "タイトルを確認するか、Wiki のページの一覧から探してください。" |
| `problem.ambiguous_title.title` | the API's problem detail `ambiguous-title`: the title | "Several pages match" | "複数のページが該当します" |
| `problem.ambiguous_title.detail` | the API's problem detail `ambiguous-title`: the detail | "More than one page matches this title, and none is nearer." | "このタイトルに該当するページが複数あり、どれが最も近いか決められません。" |
| `problem.ambiguous_title.hint` | the API's problem detail `ambiguous-title`: the hint | "Ask for one of the pages listed under candidates, by its exact title." | "candidates に挙がっているページのうち、ひとつを正確なタイトルで指定してください。" |
| `problem.redirect_broken.title` | the API's problem detail `redirect-broken`: the title | "The redirect cannot be followed" | "リダイレクトをたどれません" |
| `problem.redirect_broken.detail` | the API's problem detail `redirect-broken`: the detail | "This title is a redirect that does not lead to a page." | "このタイトルは、ページにつながっていないリダイレクトです。" |
| `problem.redirect_broken.hint` | the API's problem detail `redirect-broken`: the hint | "Ask the people who look after the wiki to fix the redirect, or ask for the page it should lead to." | "Wiki を管理する人にリダイレクトの修正を依頼するか、行き先のはずのページを直接指定してください。" |
| `problem.page_unreadable.title` | the API's problem detail `page-unreadable`: the title | "The page cannot be shown" | "ページを表示できません" |
| `problem.page_unreadable.detail` | the API's problem detail `page-unreadable`: the detail | "The page exists, but its stored text cannot be read as a page." | "ページはありますが、保存されている内容をページとして読み取れません。" |
| `problem.page_unreadable.hint` | the API's problem detail `page-unreadable`: the hint | "Ask the people who write the page to correct it." | "ページを書いている人に修正を依頼してください。" |
| `problem.invalid_title.title` | the API's problem detail `invalid-title`: the title | "Title not accepted" | "タイトルを受け付けられません" |
| `problem.invalid_title.detail` | the API's problem detail `invalid-title`: the detail | "This title cannot name a page." | "このタイトルはページの名前にできません。" |
| `problem.invalid_title.hint` | the API's problem detail `invalid-title`: the hint | "Use a title that is not empty, not too long, and has no empty part between its slashes." | "空でなく、長すぎず、スラッシュの間に空の部分がないタイトルを使ってください。" |
| `problem.no_such_view.title` | the API's problem detail `no-such-view`: the title | "View not found" | "ビューが見つかりません" |
| `problem.no_such_view.detail` | the API's problem detail `no-such-view`: the detail | "The wiki has no open view named {view}." | "この Wiki には、{view} という名前の開いているビューがありません。" |
| `problem.no_such_view.hint` | the API's problem detail `no-such-view`: the hint | "Leave the view out to use the default view of the wiki." | "ビューを指定しなければ、Wiki の既定のビューが使われます。" |
| `problem.invalid_parameter.title` | the API's problem detail `invalid-parameter`: the title | "Parameter not accepted" | "パラメーターを受け付けられません" |
| `problem.invalid_parameter.detail` | the API's problem detail `invalid-parameter`: the detail | "The parameter {parameter} is not accepted as it was given." | "パラメーター {parameter} は、指定された形では受け付けられません。" |
| `problem.invalid_parameter.hint` | the API's problem detail `invalid-parameter`: the hint | "Check the API description for what {parameter} may be." | "{parameter} に指定できるものは、API の説明で確認してください。" |
| `problem.diff_path_required.title` | the API's problem detail `diff-path-required`: the title | "A diff needs a path" | "差分にはパスが必要です" |
| `problem.diff_path_required.detail` | the API's problem detail `diff-path-required`: the detail | "A diff is always for one page, so the parameter path is required." | "差分は常にひとつのページについて求めるため、パラメーター path は必須です。" |
| `problem.diff_path_required.hint` | the API's problem detail `diff-path-required`: the hint | "Give the storage path of the page, as the raw endpoint reports it." | "raw のエンドポイントが返す、ページの保存先のパスを指定してください。" |
| `problem.invalid_cursor.title` | the API's problem detail `invalid-cursor`: the title | "Cursor not accepted" | "カーソルを受け付けられません" |
| `problem.invalid_cursor.detail` | the API's problem detail `invalid-cursor`: the detail | "The cursor is not one this server gave out." | "このサーバーが発行したものではないカーソルです。" |
| `problem.invalid_cursor.hint` | the API's problem detail `invalid-cursor`: the hint | "Start again from the first page, without a cursor." | "カーソルを付けずに、最初のページからやり直してください。" |
| `problem.not_available.title` | the API's problem detail `not-available`: the title | "Not available in this build" | "このビルドでは利用できません" |
| `problem.not_available.detail` | the API's problem detail `not-available`: the detail | "This build of the server does not offer this." | "このサーバーのビルドでは、この機能は提供されていません。" |
| `problem.not_available.hint` | the API's problem detail `not-available`: the hint | "Check the API description of this server for what it offers." | "このサーバーが提供するものは、API の説明で確認してください。" |
| `problem.unavailable.title` | the API's problem detail `unavailable`: the title | "Cannot be read now" | "現在は読み取れません" |
| `problem.unavailable.detail` | the API's problem detail `unavailable`: the detail | "The server could not read the wiki just now." | "サーバーが今、Wiki を読み取れませんでした。" |
| `problem.unavailable.hint` | the API's problem detail `unavailable`: the hint | "Try again in a little while." | "しばらくしてから、もう一度お試しください。" |
| `problem.unavailable.unchecked_detail` | the API's problem detail `unavailable` with the `reason` `not-checked-yet`: the detail, in place of the one above | "The text cannot be checked yet: whose it is has not been settled, so none of it is given." | "この本文はまだ確認できません。誰の書いたものか確かめられていないため、本文は何も表示しません。" |
| `problem.failed.title` | the API's problem detail `failed`: the title | "The request failed" | "リクエストに失敗しました" |
| `problem.failed.detail` | the API's problem detail `failed`: the detail | "Something went wrong on the server, so the request was not served." | "サーバー側で問題が起きたため、リクエストを処理できませんでした。" |
| `problem.failed.hint` | the API's problem detail `failed`: the hint | "Try again in a little while, and tell the person who runs this server if it keeps happening." | "しばらくしてからもう一度お試しになり、続く場合はこのサーバーの管理者にお知らせください。" |
| `problem.method_not_allowed.title` | the API's problem detail `method-not-allowed`: the title | "Method not allowed" | "このメソッドは使えません" |
| `problem.method_not_allowed.detail` | the API's problem detail `method-not-allowed`: the detail | "This address of the API does not take that method." | "この API のこのアドレスでは、そのメソッドを使えません。" |
| `problem.method_not_allowed.hint` | the API's problem detail `method-not-allowed`: the hint | "The API description of this server lists the methods each address takes." | "各アドレスで使えるメソッドは、このサーバーの API の説明に載っています。" |
| `page.link_history` | under a page, the link to its history | "History of this page" | "このページの履歴" |
| `title.history` | the title of a page's history; `{page}` is the page's title, `{wiki}` the wiki's name | "History of {page} · {wiki} · {product}" | "{page} の履歴 · {wiki} · {product}" |
| `history.heading` | the heading of a page's history; `{title}` is the page's title | "History of {title}" | "{title} の履歴" |
| `history.intro` | the sentence under the heading, above the list of changes | "These changes touched this page. The newest is first." | "このページに関わった変更です。新しい順に並んでいます。" |
| `history.current` | a link from the history, the difference and the permalink to the page itself; `{title}` is its title | "The current version of {title}" | "{title} の現在の版" |
| `history.none` | in place of the list when no change touched the page | "No change to this page was found." | "このページに関わる変更は見つかりませんでした。" |
| `history.none_so_far` | in place of the list when none of the changes read so far touched the page and older ones remain | "No change to this page was found among those read so far. Older changes may have touched it." | "ここまでに読み込んだ変更の中に、このページに関わるものは見つかりませんでした。さらに古い変更に含まれている可能性があります。" |
| `history.older` | the link under the list that goes on to older changes | "Look at older changes" | "さらに古い変更を見る" |
| `history.beyond` | under the list when the wiki has more changes than are read at once | "This wiki has more changes than are read at once. The oldest are not listed here." | "この Wiki には一度に読み込める数より多くの変更があります。いちばん古い変更はここには表示されません。" |
| `history.change_label` | the name of one change, a link to its page; `{number}` is its place in the history, counting from the first | "Change {number}" | "変更 {number}" |
| `history.link_diff` | a link from a change in a page's history to what that change did to the page; `{number}` as above | "What change {number} did to this page" | "変更 {number} でこのページがどう変わったか" |
| `history.link_version` | a link from a change in a page's history to the page as it was after that change (a permalink); `{number}` as above | "The page after change {number}" | "変更 {number} の後のページ" |
| `people.proposed_by` | beside a change: who put the change forward; `{name}` is a person's name, an anonymous contributor or the wiki service | "Proposed by {name}" | "提案者: {name}" |
| `people.accepted_by` | beside a change: who took it into the history; `{name}` as above | "Accepted by {name}" | "受け入れた人: {name}" |
| `people.made_by` | beside a change the wiki service made itself (a start, an import); `{name}` is the wiki service | "Made by {name}" | "変更した人: {name}" |
| `people.service` | a name in the three messages above and in the signed line of a change: the wiki service itself | "the wiki service" | "Wiki サービス" |
| `people.anonymous` | a name in the messages above: someone who proposed without an account; `{token}` is the temporary name the wiki gave them | "an anonymous contributor ({token})" | "匿名の投稿者（{token}）" |
| `people.unrecorded` | beside a change whose record does not name the people | "The record of this change does not say who made it." | "この変更の記録には、誰が行ったかが書かれていません。" |
| `people.imported` | beside a change that replayed one revision of an imported wiki: the author, date and summary the imported wiki gave, said as that wiki's, never as this wiki's or a person's signature; `{name}` is the author's name in the imported wiki (`people.imported_name`, `people.imported_hidden` or `people.imported_unnamed`), `{date}` is the imported wiki's date (`people.imported_date`), `{summary}` is its summary or `people.imported_hidden` | "Imported. Originally by {name}, {date}: {summary}" | "インポートされた変更。元の作成者: {name}、{date}: {summary}" |
| `people.imported_no_summary` | as above, for a revision whose imported wiki gave no summary; the placeholders are as above | "Imported. Originally by {name}, {date}" | "インポートされた変更。元の作成者: {name}、{date}" |
| `people.imported_name` | an author's name from the wiki an import came from, marked as that wiki's: it is text, never linked to or matched with an account of this wiki; `{name}` is the name as that wiki gave it | "{name} (a name in the wiki it was imported from)" | "{name}（インポート元での名前）" |
| `people.imported_hidden` | in place of an author or a summary that the wiki an import came from hid before it was exported | "hidden in the wiki it was imported from" | "インポート元で非表示" |
| `people.imported_unnamed` | in place of an author's name when the wiki an import came from gave none | "an author the imported wiki did not name" | "インポート元で名前のない作成者" |
| `people.imported_date` | the date the imported wiki gives a revision of an import, labelled as that wiki's, never as the day of the import; `{date}` is a date and time in UTC | "{date} (originally)" | "{date}（元の日時）" |
| `people.former_member` | in place of the name of a deleted account, wherever a person of a change is named; `{id}` is the last 8 characters of the account's id. A status, never a name or a link | "former member {id}" | "元メンバー {id}" |
| `people.imported_name_removed` | the sentence of an imported change whose original author's name the person who runs this server took out; `{date}` is `people.imported_date`, `{summary}` the source's | "Imported. Originally by an author (name removed by the person who runs this server), {date}: {summary}" | "インポートされた変更。元の作成者: （名前はこのサーバーの管理者が削除）、{date}: {summary}" |
| `people.imported_name_removed_no_summary` | the same, where no summary is shown | "Imported. Originally by an author (name removed by the person who runs this server), {date}" | "インポートされた変更。元の作成者: （名前はこのサーバーの管理者が削除）、{date}" |
| `import.notice` | on a wiki's history and on a page's history, when changes of the wiki were imported from a bundle; `{origin}` is `import.notice_origin`, `import.notice_origin_unnamed` or one of the origin's own words, as text; `{date}` is the day of the import, in UTC | "Imported from {origin} on {date}." | "{origin} から {date} にインポートしました。" |
| `import.notice_origin` | the wiki an import came from, when the bundle names both its name and its address: as text and never as a link | "{name} ({address})" | "{name}（{address}）" |
| `import.notice_origin_unnamed` | the wiki an import came from, when the bundle names neither a name nor an address | "a bundle that names no origin" | "インポート元を示していないバンドル" |
| `import.notice_checks_verified` | under the import notice: the bundle had checksums and every file matched; they show the files are the ones that were checked, not who made them | "The files of the bundle were checked against its checksums." | "バンドルのファイルは、チェックサムと照合しました。" |
| `import.notice_checks_none` | under the import notice: the bundle had no checksums | "The bundle had no checksums, so its files were not checked." | "バンドルにチェックサムがなかったため、ファイルの照合は行っていません。" |
| `import.notice_license_declared` | under the import notice: the bundle declared no license and the admin who ran the import did | "The license was declared by the importing admin; the bundle declared none." | "ライセンスは、バンドルではなく、インポートを実行した管理者が宣言したものです。" |
| `flag.undo` | a mark on a change that undoes earlier changes | "Undoes earlier changes" | "以前の変更を取り消す変更" |
| `flag.import` | a mark on a change that brought in content from another source | "Import" | "インポート" |
| `flag.service` | a mark on a change the wiki service made itself | "Made by the wiki service itself" | "Wiki サービス自身が行った変更" |
| `flag.first` | a mark on the first change of a wiki | "The first change of this wiki" | "この Wiki の最初の変更" |
| `event.created` | what a change did to the page whose history is shown | "The page was created" | "ページが作成されました" |
| `event.edited` | as above | "The page was edited" | "ページが編集されました" |
| `event.deleted` | as above | "The page was removed" | "ページが削除されました" |
| `event.moved_from` | as above; `{title}` is the title the page had before | "The page was moved here from {title}" | "ページは {title} から移動されました" |
| `event.moved_to` | as above; `{title}` is the title the page has now | "The page was moved to {title}" | "ページは {title} へ移動されました" |
| `event.not_inspected` | in place of the above when the change is too large to list what it did | "This change is too large to list what it did, so it may have touched this page." | "この変更は大きすぎて内容を一覧できないため、このページに関わっている可能性があります。" |
| `title.change` | the title of a change's page; `{number}` is its place in the history | "Change {number} · {wiki} · {product}" | "変更 {number} · {wiki} · {product}" |
| `change.heading` | the heading of a change's page | "Change {number}" | "変更 {number}" |
| `change.signed` | the label on a change's page: it was signed into the history. It says nothing about who signed or whether the history was checked | "Signed into the history" | "署名して履歴に記録済み" |
| `change.signed_by` | under the label above, for a change that came from a proposal | "Signed by the wiki service on behalf of {proposer}, accepted by {acceptor}." | "Wiki サービスが {proposer} に代わって署名し、{acceptor} が受け入れました。" |
| `change.signed_service` | under the label above, for a change the wiki service made itself | "Signed by the wiki service." | "Wiki サービスが署名しました。" |
| `change.did_heading` | the heading over what a change did | "What this change did" | "この変更の内容" |
| `change.did_none` | in place of the list when the change has nothing to list | "This change has nothing to list." | "この変更に一覧できる内容はありません。" |
| `change.did_added` | one thing a change did; `{title}` is a link to the page | "Added the page {title}" | "ページ {title} を追加しました" |
| `change.did_edited` | as above | "Edited the page {title}" | "ページ {title} を編集しました" |
| `change.did_removed` | as above | "Removed the page {title}" | "ページ {title} を削除しました" |
| `change.did_moved` | as above; `{from}` and `{to}` are the old and the new title | "Moved the page {from} to {to}" | "ページ {from} を {to} へ移動しました" |
| `change.did_file_added` | as above, for something that is not a page (an attachment, a manifest) | "Added an attachment or another file that is not a page" | "ページではない添付ファイルなどを追加しました" |
| `change.did_file_edited` | as above | "Edited an attachment or another file that is not a page" | "ページではない添付ファイルなどを編集しました" |
| `change.did_file_removed` | as above | "Removed an attachment or another file that is not a page" | "ページではない添付ファイルなどを削除しました" |
| `change.did_file_moved` | as above, when a move involves something that is not a page | "Moved an attachment or another file that is not a page" | "ページではない添付ファイルなどを移動しました" |
| `change.file_plain` | inside a sentence about a change that moved a hidden file: the other side of the move, a file that is not hidden, not named (the 0.6.0 build's N-4) | "a file" | "ファイル" |
| `change.file_hidden` | in the list of what a change did: a file that moderation hides, for everyone who may not moderate (a hidden file's name is the moderate rung's alone; N-4) | "a file (hidden)" | "ファイル（非表示）" |
| `change.file_hidden_named` | the same, for the moderate rung, which is told the name (N-4); `{name}` is the file's name | "the file {name} (hidden)" | "ファイル {name}（非表示）" |
| `change.did_hidden_added` | in that list: the change added a file that moderation hides; `{file}` is `change.file_hidden` or `change.file_hidden_named` | "Added {file}" | "{file} を追加しました" |
| `change.did_hidden_edited` | as above, edited | "Edited {file}" | "{file} を編集しました" |
| `change.did_hidden_removed` | as above, removed | "Removed {file}" | "{file} を削除しました" |
| `change.did_hidden_moved` | as above, moved; `{from}` and `{to}` are each one of the three file words above | "Moved {from} to {to}" | "{from} を {to} へ移動しました" |
| `change.did_more` | under the list when the change did more than is listed; `{count}` is how many more | "{count} more item is not listed." / "{count} more items are not listed." | "ほかに {count} 件は一覧に含まれていません。" |
| `change.too_large` | in place of the list when the change is too large to describe | "This change is too large to list what it did." | "この変更は大きすぎて、内容を一覧できません。" |
| `change.moved` | the notice on a change page reached from an old id after a permanent removal rebuilt the history; `{date}` is when | "The address you used has changed: the history was rebuilt by a permanent removal on {date}, and the same change has a new id. This is the change you asked for; use this address from now on." | "この変更のアドレスが変わりました。{date} に完全削除によって履歴が再構築され、同じ変更に新しい ID が付きました。このページがお探しの変更です。今後はこのアドレスをお使いください。" |
| `change.no_effect` | on a change's page, where nothing of the change is left since a permanent removal rebuilt the history; `{date}` is a date and time in UTC | "This change has no effect since the history was rebuilt on {date}." | "{date} に履歴が再構築されてから、この変更が影響を与える内容はありません。" |
| `change.link_diff` | beside an edited page in a change: a link to what the change did to that page; `{title}` is its title | "What this change did to {title}" | "この変更で {title} がどう変わったか" |
| `change_none.heading` | the heading of the page for a change, a difference or a permalink that this wiki does not have | "There is no such change" | "そのような変更はありません" |
| `change_none.body` | its sentence | "This wiki has no change at this address. Check the address, or open the history of a page and follow a link from there." | "このアドレスに対応する変更は、この Wiki にはありません。アドレスを確認するか、ページの履歴を開いてリンクをたどってください。" |
| `title.diff` | the title of a page's difference; `{page}` is the page's title | "Changes to {page} · {wiki} · {product}" | "{page} の変更点 · {wiki} · {product}" |
| `diff.heading` | the heading of a page's difference | "Changes to {title}" | "{title} の変更点" |
| `diff.from_to` | under the heading: what is compared; `{from}` and `{to}` are links to the two changes | "From {from} to {to}." | "{from} から {to} まで。" |
| `diff.summary_heading` | the heading of the text summary of a difference | "Summary" | "概要" |
| `diff.summary_added` | a line of the summary: how many lines the difference adds | "{count} line added" / "{count} lines added" | "{count} 行追加" |
| `diff.summary_removed` | a line of the summary: how many lines the difference removes | "{count} line removed" / "{count} lines removed" | "{count} 行削除" |
| `diff.summary_none` | in place of the summary when no line differs | "No line differs." | "異なる行はありません。" |
| `diff.status_added` | under the summary: the page is new at the second point | "The page did not exist at the first point and exists at the second." | "このページは、比較の前の時点には存在せず、後の時点に存在します。" |
| `diff.status_removed` | under the summary: the page is gone at the second point | "The page existed at the first point and does not exist at the second." | "このページは、比較の前の時点に存在し、後の時点には存在しません。" |
| `diff.status_unchanged` | under the summary: nothing differs | "The page is the same at both points." | "このページは、どちらの時点でも同じです。" |
| `diff.no_lines` | under the summary: the lines cannot be shown | "The lines of this page cannot be shown. It may not be text, or it could not be compared." | "このページの行は表示できません。テキストではないか、比較できなかった可能性があります。" |
| `diff.truncated` | under the lines when the difference is longer than is shown; `{limit}` is how many lines are shown | "Only the first {limit} lines are shown." | "最初の {limit} 行だけを表示しています。" |
| `diff.refinement` | above the lines: where the marked words come from | "Marked words are found by inklkunn, which compares the changed lines word by word. The lines themselves come from prikk." | "印の付いた語は、inklkunn が変更された行を語ごとに比べて見つけたものです。行そのものは prikk が出力したものです。" |
| `diff.hunk_near` | the heading of one group of changed lines; `{line}` is the line of the page where the group begins | "Changes near line {line}" | "{line} 行目付近の変更箇所" |
| `diff.hunk_plain` | as above, when the line is not known | "Changes" | "変更箇所" |
| `diff.hunk_raw` | above a group of lines that could not be read as changes and is shown as it is | "These lines could not be read as a list of changes. They are shown as they are." | "この部分は差分として読み取れませんでした。そのまま表示しています。" |
| `diff.added_label` | read aloud before an added line (not shown on screen) | "Added:" | "追加:" |
| `diff.removed_label` | read aloud before a removed line (not shown on screen) | "Removed:" | "削除:" |
| `diff.no_newline` | in place of a line that says the text ends without a line break | "The text ends here without a line break." | "ここでテキストは改行なしで終わっています。" |
| `title.at` | the title of a page as it was after a change (a permalink); `{page}` is its title, `{number}` the change | "{page} after change {number} · {wiki} · {product}" | "変更 {number} の後の {page} · {wiki} · {product}" |
| `at.banner` | the banner above a page shown as it was after a change; `{change}` is a link to that change | "This is the page as it was after {change}." | "これは {change} の後のページです。" |
| `at.current` | under the banner above; `{current}` is a link to the page as it is now | "Go to {current}." | "{current} へ移動できます。" |
| `at.current_label` | the words of the link in the message above | "the current version of this page" | "このページの現在の版" |
| `at.links` | the last line of the banner above; says that the links in the page lead to the pages as they are now | "The links in this page lead to the pages as they are now, not as they were then." | "このページ内のリンクは、当時のページではなく、現在のページにつながっています。" |
| `at.missing_heading` | the heading of the page for a permalink to a point before the page existed, or after it was removed | "The page did not exist then" | "そのときこのページはありませんでした" |
| `at.missing_body` | its sentence; `{title}` is the title asked for, `{change}` the name of the change, which a link under it opens | "After {change}, this wiki had no page titled {title}." | "{change} の後、この Wiki に {title} というタイトルのページはありませんでした。" |
| `wiki.nav_changes` | a link in the navigation bar of a wiki's pages, to the recent changes | "Recent changes" | "最近の変更" |
| `wiki.nav_search` | a link in the navigation bar of a wiki's pages, to the search | "Search" | "検索" |
| `wiki.nav_health` | a link in the navigation bar of a wiki's pages, to the lists of what can be improved | "Wiki health" | "Wiki の健全性" |
| `title.changes` | the title of the recent changes page | "Recent changes · {wiki} · {product}" | "最近の変更 · {wiki} · {product}" |
| `changes.heading` | the heading of the recent changes page | "Recent changes" | "最近の変更" |
| `changes.intro` | under the heading of the recent changes page; `{wiki}` is the wiki's name | "The changes recorded in the history of {wiki}, newest first." | "{wiki} の履歴に記録された変更を、新しい順に表示しています。" |
| `changes.seen_note` | under the recent changes: why the time shown is not the time of the change | "The history does not record when a change was made, so each change shows when this server first saw it." | "履歴には変更を行った日時が記録されないため、各変更にはこのサーバーが初めて確認した日時を表示しています。" |
| `changes.filter_legend` | the name of the group of filters on the recent changes page | "Choose which changes to show" | "表示する変更を選ぶ" |
| `changes.filter_namespace` | the label of the field that limits the changes to the pages under a title | "Only pages under this title" | "このタイトルの下にあるページのみ" |
| `changes.filter_namespace_hint` | the hint of that field | "For example Guides shows changes to Guides/Setup. Leave it empty for all pages." | "たとえば Guides と入力すると、Guides/Setup への変更が表示されます。空欄にするとすべてのページが対象になります。" |
| `changes.filter_view` | the label of the view choice, and the heading of the column that names a change's view | "View" | "ビュー" |
| `changes.all_views` | the choice that shows the changes of every view | "All views" | "すべてのビュー" |
| `changes.filter_automated` | the label of the choice about changes the wiki service made itself (imports, creating the wiki) | "Changes made by the wiki service itself or with the help of a machine" | "Wiki サービス自身または自動化ツールの補助による変更" |
| `changes.opt_show` | a choice: show those changes together with the others | "Show them" | "表示する" |
| `changes.opt_hide` | a choice: leave those changes out | "Hide them" | "表示しない" |
| `changes.opt_only` | a choice: show only those changes | "Show only them" | "それらのみ表示する" |
| `changes.filter_apply` | the button of the filters | "Show these changes" | "この条件で表示" |
| `changes.active_heading` | the heading of the list of filters in use, shown when the list is filtered | "The list is filtered" | "一覧は絞り込まれています" |
| `changes.active_namespace` | an item of the filters in use; `{namespace}` is the title typed | "Only pages under {namespace}" | "{namespace} の下にあるページのみ" |
| `changes.active_page` | an item of the filters in use on a page's own list of changes; `{page}` is its title | "Only changes to the page {page}" | "ページ {page} への変更のみ" |
| `changes.active_view` | an item of the filters in use; `{view}` is the view's name | "Only the view {view}" | "ビュー {view} のみ" |
| `changes.active_hide` | an item of the filters in use | "Changes made by the wiki service itself or with the help of a machine are hidden" | "Wiki サービス自身または自動化ツールの補助による変更は表示していません" |
| `changes.active_only` | an item of the filters in use | "Only changes made by the wiki service itself or with the help of a machine" | "Wiki サービス自身または自動化ツールの補助による変更のみ" |
| `changes.clear` | a link that removes every filter | "Show all changes" | "すべての変更を表示" |
| `changes.caption` | the caption of the table of changes | "Changes, newest first" | "変更の一覧（新しい順）" |
| `changes.col_change` | the heading of the column with each change's summary | "Change" | "変更" |
| `changes.col_people` | the heading of the column that says who made each change | "People" | "関わった人" |
| `changes.col_pages` | the heading of the column that lists the pages each change touched | "Pages" | "ページ" |
| `changes.col_seen` | the heading of the column with the time this server first saw each change | "First seen here" | "初めて確認した日時" |
| `changes.proposed_by` | in a change's row; `{person}` is who proposed it | "Proposed by {person}" | "提案者: {person}" |
| `changes.accepted_by` | in a change's row; `{person}` is who accepted it | "Accepted by {person}" | "受け入れた人: {person}" |
| `changes.made_by` | in the row of a change nobody proposed; `{person}` is who made it | "Made by {person}" | "変更した人: {person}" |
| `changes.person_anonymous` | a person in a change's row; `{token}` is the temporary name an anonymous visitor was given | "an anonymous visitor ({token})" | "匿名の訪問者（{token}）" |
| `changes.person_service` | a person in a change's row; `{label}` is the name the service gave itself | "{label}, the wiki service" | "Wiki サービス（{label}）" |
| `changes.foreign` | in the row of a change that was not recorded through this service | "Recorded outside this service, so the people are not known." | "このサービスの外で記録されたため、関わった人は不明です。" |
| `changes.rollback` | in the row of a change that undoes earlier ones | "Undoes earlier changes" | "以前の変更を取り消す変更" |
| `changes.no_pages` | in the pages column of a change that touched no page | "No pages" | "ページなし" |
| `changes.pages_unavailable` | in the pages column when the pages of a change could not be read | "The pages of this change could not be read just now." | "この変更のページを今は取得できませんでした。" |
| `changes.page_gone` | a page a change touched that is no longer there; `{title}` is its title | "{title} (no longer there)" | "{title}（現在は存在しません）" |
| `changes.none` | in place of the table when there is no change to show | "There are no changes to show." | "表示できる変更はありません。" |
| `changes.more` | under the table when older changes exist than the ones looked through | "Older changes exist than these. Only the newest changes were looked through." | "これより古い変更もあります。調べたのは新しい変更のみです。" |
| `changes.pages_missing` | under the table when some changes could not be matched to their pages | "Some changes could not be matched to their pages just now, so this list may miss changes." | "一部の変更はページとの対応を今は確認できなかったため、この一覧には載っていない変更がある可能性があります。" |
| `changes.hidden` | under the table when changes to pages the reader may not read were left out | "Changes to pages you may not read are not shown." | "閲覧できないページへの変更は表示していません。" |
| `changes.feed` | a link to the Atom feed of the changes shown | "Follow these changes in a feed reader (Atom)" | "これらの変更をフィードリーダーで購読する（Atom）" |
| `feed.title_wiki` | the title of the feed of a wiki's changes; `{wiki}` is its name | "Recent changes · {wiki}" | "最近の変更 · {wiki}" |
| `feed.title_namespace` | the title of the feed of the changes under a title | "Recent changes under {namespace} · {wiki}" | "{namespace} の下の最近の変更 · {wiki}" |
| `feed.title_page` | the title of the feed of one page's changes | "Changes to {page} · {wiki}" | "{page} への変更 · {wiki}" |
| `feed.pages` | the text of a feed entry; `{pages}` is the titles of the pages the change touched | "Pages: {pages}" | "ページ: {pages}" |
| `feed.proposals_title` | the title of the feed of a wiki's proposals; `{wiki}` is its name | "Proposals · {wiki}" | "提案 · {wiki}" |
| `feed.proposal_opened` | the title of a feed entry for a proposal that was sent for review; `{summary}` is its summary, or the words that say it is hidden | "Proposed: {summary}" | "提案: {summary}" |
| `feed.proposal_decided` | the title of a feed entry for a proposal that was decided or taken back; `{state}` is its state's word (`state.accepted`, `state.declined`, `state.withdrawn`, `state.superseded`), `{summary}` as above | "{state}: {summary}" | "{state}: {summary}" |
| `feed.proposal_by` | the text of a feed entry of a proposal; `{author}` is the proposer's name, or the word that says it is hidden | "Proposed by {author}" | "提案者: {author}" |
| `title.search` | the title of the search page | "Search · {wiki} · {product}" | "検索 · {wiki} · {product}" |
| `search.heading` | the heading of the search page | "Search" | "検索" |
| `search.label` | the label of the search field | "Search the titles and aliases of pages" | "ページのタイトルと別名を検索" |
| `search.button` | the button of the search form | "Search" | "検索する" |
| `search.scope` | under the search field: what the search looks through | "Search finds pages by their titles and aliases. Searching the text of pages arrives in a later release." | "検索の対象はページのタイトルと別名です。ページ本文の検索は、今後のリリースで提供されます。" |
| `search.empty` | on the search page before anything was searched for | "Type a title, or part of one, to search for." | "検索するタイトル、またはその一部を入力してください。" |
| `search.results_heading` | the heading of the results; `{query}` is what was searched for | "Pages found for {query}" | "「{query}」で見つかったページ" |
| `search.matched_title` | before the part of a result that matched, when it is the page's title | "Title:" | "タイトル:" |
| `search.matched_alias` | before the part of a result that matched, when it is one of the page's aliases | "Alias:" | "別名:" |
| `search.none` | when nothing was found; `{query}` is what was searched for | "No page has {query} in its title or aliases." | "タイトルにも別名にも「{query}」を含むページはありません。" |
| `search.cut` | under the results when only the best matches are listed | "Only the best matches are listed. Type more of the title to narrow the search." | "一致度の高いものだけを表示しています。タイトルをもう少し入力すると絞り込めます。" |
| `search.exact` | when the search words name a page that exists | "A page with this title exists already." | "このタイトルのページはすでにあります。" |
| `search.similar_heading` | the heading of the pages whose titles resemble what was searched for, shown before the offer to create it | "Pages with similar titles" | "タイトルが似ているページ" |
| `search.create_heading` | the heading of the offer to create the page searched for | "Create this page" | "このページを作成する" |
| `search.create` | the label of a button that cannot be pressed yet; `{title}` is the title searched for | "Create “{title}”" | "「{title}」を作成する" |
| `opensearch.description` | the description of the search in a browser's list of search engines; `{wiki}` is the wiki's name | "Search the titles and aliases of {wiki}" | "{wiki} のページをタイトルと別名で検索" |
| `title.health` | the title of the page that lists what can be improved | "Wiki health · {wiki} · {product}" | "Wiki の健全性 · {wiki} · {product}" |
| `health.heading` | the heading of that page; `{wiki}` is the wiki's name | "Health of {wiki}" | "{wiki} の健全性" |
| `health.intro` | under that heading | "These lists show where the wiki can be improved. Each row says what would resolve it." | "これらの一覧は、Wiki を改善できる箇所を示します。各行には、解決するための対応が書かれています。" |
| `health.wanted_name` | the name of the list of titles that are linked and have no page | "Wanted pages" | "未作成のページ" |
| `health.wanted_desc` | what that list shows | "A wanted page is a title that pages link to and that no page has yet." | "ページからリンクされているのに、まだ存在しないタイトル。" |
| `health.orphans_name` | the name of the list of pages nothing links to | "Orphan pages" | "孤立したページ" |
| `health.orphans_desc` | what that list shows | "An orphan page is a page that no other page links to." | "ほかのどのページからもリンクされていないページ。" |
| `health.dead_ends_name` | the name of the list of pages that link to nothing | "Dead-end pages" | "行き止まりのページ" |
| `health.dead_ends_desc` | what that list shows | "A dead-end page is a page that links to no other page." | "ほかのどのページにもリンクしていないページ。" |
| `health.redirects_name` | the name of the list of redirects with a problem | "Redirect problems" | "リダイレクトの問題" |
| `health.redirects_desc` | what that list shows | "Redirects that lead nowhere, go round in a circle, run too long, or lead to another redirect." | "行き先がない、循環している、長すぎる、または別のリダイレクトに続くリダイレクト。" |
| `health.help_name` | the name of the list of pages marked as needing work | "Pages that want help" | "手助けが必要なページ" |
| `health.help_desc` | what that list shows | "Pages marked as work in progress, draft or stub." | "作業中、下書き、またはスタブの印が付いているページ。" |
| `health.stale_name` | the name of the list of pages that changed longest ago | "Pages unchanged longest" | "長く変更されていないページ" |
| `health.stale_desc` | what that list shows | "Pages whose latest change is the oldest among the recent changes." | "最近の変更の中で、最後に変更された時期がいちばん古いページ。" |
| `health.back` | a link from one list back to the page that names them all | "All health lists" | "Wiki の健全性の一覧すべて" |
| `health.col_page` | the heading of the column with a page's title | "Page" | "ページ" |
| `health.col_wanted` | the heading of the column with a wanted title | "Wanted title" | "未作成のタイトル" |
| `health.col_linked` | the heading of the column that counts the pages linking to a title | "Pages linking to it" | "リンクしているページ数" |
| `health.col_action` | the heading of the column that says what would resolve each row | "What would resolve it" | "解決するための対応" |
| `health.col_target` | the heading of the column with a redirect's target | "Points to" | "リダイレクト先" |
| `health.col_problem` | the heading of the column that names a redirect's problem | "Problem" | "問題" |
| `health.col_mark` | the heading of the column that says how a page is marked | "Marked as" | "付いている印" |
| `health.col_changed` | the heading of the column that says when a page last changed | "Last change" | "最後の変更" |
| `health.see_links` | a link to the pages that link to a wanted title; `{title}` is that title | "Pages that link to {title}" | "{title} にリンクしているページ" |
| `health.propose_page` | beside it, in the same row of the wanted pages: the link to the form that proposes the page; `{title}` is that title | "Propose this page ({title})" | "このページを提案する（{title}）" |
| `health.wanted_action` | the action beside a wanted title | "Add a page with this title, or change the links that point to it." | "このタイトルのページを追加するか、リンクを修正します。" |
| `health.orphans_action` | the action beside an orphan page | "Link to this page from a related page, so that readers can find it." | "関連するページからこのページへリンクして、読者が見つけられるようにします。" |
| `health.dead_ends_action` | the action beside a dead-end page | "Add links from this page to related pages." | "このページから関連するページへのリンクを追加します。" |
| `health.problem_broken` | a redirect's problem | "The target is not a page." | "リダイレクト先がページではありません。" |
| `health.problem_loop` | a redirect's problem | "The redirects lead round in a circle." | "リダイレクトが循環しています。" |
| `health.problem_long` | a redirect's problem | "The chain of redirects is too long." | "リダイレクトの連鎖が長すぎます。" |
| `health.problem_double` | a redirect's problem | "The target is itself a redirect." | "リダイレクト先がさらに別のリダイレクトです。" |
| `health.action_broken` | the action beside a redirect whose target is no page | "Point it at a page that exists, or remove the redirect." | "存在するページを指すように直すか、リダイレクトを削除します。" |
| `health.action_loop` | the action beside redirects that go round in a circle | "Make one of the redirects point at a real page." | "どれか一つのリダイレクトを、実在するページに向けます。" |
| `health.action_long` | the action beside a chain of redirects that is too long | "Point the first redirect straight at the final page." | "最初のリダイレクトを最終的なページに直接向けます。" |
| `health.action_double` | the action beside a redirect to a redirect | "Point this redirect straight at the final page." | "このリダイレクトを最終的なページに直接向けます。" |
| `health.mark_wip` | how a page is marked | "Work in progress" | "作業中" |
| `health.mark_draft` | how a page is marked | "Draft" | "下書き" |
| `health.mark_stub` | how a page is marked | "Stub" | "スタブ" |
| `health.help_action` | the action beside a page that wants help | "Finish or improve the page, then remove the mark." | "ページを仕上げるか改善してから、その印を外します。" |
| `health.stale_never` | in the last change column of a page the recent changes did not touch | "Not changed in the recent changes looked through" | "確認した最近の変更の中では変更されていません" |
| `health.stale_seen` | in the last change column; `{when}` is when this server first saw the change | "In a change first seen {when}" | "{when} に初めて確認された変更" |
| `health.stale_action` | the action beside a page unchanged for long | "Read the page, and update it if it is out of date." | "ページを読み、古くなっていれば更新します。" |
| `health.stale_window` | under the list of pages unchanged longest; `{limit}` is how many of the newest changes were looked through | "The history does not say when a page last changed, so this list looks only through the newest {limit} changes." | "履歴にはページが最後に変更された時期が記録されないため、この一覧では新しい {limit} 件の変更だけを確認しています。" |
| `health.none_wanted` | in place of the list of wanted pages when there are none | "No page is wanted: every link leads to a page." | "未作成のページはありません。すべてのリンクがページにつながっています。" |
| `health.none_orphans` | in place of the list of orphan pages when there are none | "Every page has a page that links to it." | "すべてのページが、ほかのページからリンクされています。" |
| `health.none_dead_ends` | in place of the list of dead-end pages when there are none | "Every page links to another page." | "すべてのページが、ほかのページにリンクしています。" |
| `health.none_redirects` | in place of the list of redirect problems when there are none | "Every redirect leads to a page." | "すべてのリダイレクトがページにつながっています。" |
| `health.none_help` | in place of the list of pages that want help when there are none | "No page is marked as needing help." | "手助けが必要という印が付いているページはありません。" |
| `health.none_stale` | in place of the list of pages unchanged longest when the wiki has no page | "There are no pages to list." | "表示できるページはありません。" |
| `health.knowledge_name` | the name of the list of claim and source files that cannot be read | "Knowledge files that cannot be read" | "読み取れない知識ファイル" |
| `health.knowledge_desc` | what that list shows | "Claim and source files that are not in the form the wiki reads. Nothing is read from them, and the pages are not affected." | "Wiki が読める形になっていない、主張と出典のファイル。これらからは何も読み取られず、ページには影響しません。" |
| `health.col_file` | the heading of the column with a file's place in the repository | "File" | "ファイル" |
| `health.col_rule` | the heading of the column that says what is wrong with a file | "What is wrong" | "問題の内容" |
| `health.knowledge_action` | in each row of that list: what would resolve it (RFC 006 D-10; it replaced *propose a corrected file, or propose to remove it*) | "Someone who may moderate this wiki can replace it with a file that can be read, or retire it." | "この Wiki でモデレーションを行える役割を持つ人が、読み取れるファイルに置き換えるか、役目を終えたことにできます。" |
| `health.none_knowledge` | in place of that list when there is no file to list | "Every knowledge file can be read." | "読み取れない知識ファイルはありません。" |
| `health.rule_path` | a reason in that list: the file is in the wrong place or has a badly formed id | "The file is not in knowledge/claims or knowledge/sources, or its name is not a well formed id followed by .yaml." | "ファイルが knowledge/claims にも knowledge/sources にもないか、ファイル名が「正しい形式の id + .yaml」になっていません。" |
| `health.rule_not_text` | a reason in that list | "The file is not UTF-8 text." | "ファイルが UTF-8 のテキストではありません。" |
| `health.rule_too_long` | a reason in that list | "The file is longer than a knowledge file may be." | "ファイルが、知識ファイルとして許される長さを超えています。" |
| `health.rule_syntax` | a reason in that list | "The text is not in the plain YAML subset the wiki reads." | "テキストが、Wiki が読む単純な YAML の範囲に収まっていません。" |
| `health.rule_missing` | a reason in that list | "A key the format requires is missing." | "形式で必須のキーがありません。" |
| `health.rule_unknown` | a reason in that list | "The file has a key the format does not have." | "形式にないキーがあります。" |
| `health.rule_type` | a reason in that list | "A value is not of the shape its key needs." | "値の形が、そのキーに必要な形ではありません。" |
| `health.rule_number` | a reason in that list | "A number appears where the format has none. Write dates and years as text." | "形式上、数値が入らない場所に数値があります。日付や年は文字列で書いてください。" |
| `health.rule_value` | a reason in that list | "A value is outside the words, or the form, its key allows." | "値が、そのキーで許される語や形式の外にあります。" |
| `health.rule_id` | a reason in that list | "An identifier is not well formed." | "識別子の形式が正しくありません。" |
| `health.rule_duplicate` | a reason in that list | "The same entry appears twice." | "同じ項目が 2 回現れています。" |
| `health.rule_bounds` | a reason in that list | "A list or a text is longer than the format allows." | "リストまたはテキストが、形式で許される長さを超えています。" |
| `health.rule_reference` | a reason in that list | "The file names a source or a claim the wiki does not have, or sources that replace one another in a circle." | "Wiki にない出典または主張が指定されているか、置き換えの連なりが循環しています。" |
| `health.rule_anchor` | a reason in that list | "An expression names a page, or a paragraph of a page, that the wiki does not have." | "表現が、Wiki にないページまたはページ内の段落を指しています。" |
| `health.rule_in_use` | a reason in that list | "The file is removed while another file still names it." | "別のファイルから指定されているファイルが削除されています。" |
| `health.rule_owned` | a reason in that list | "The change also changes a page key that only the service writes." | "サービスだけが書くページのキーも変更されています。" |
| `health.rule_status` | a reason in that list | "The change sets a community status, a review date or an availability, changes or removes a source link a claim already has, or changes a source that was checked in its title, author, date, reference or the source that replaces it, outside a curation proposal." | "コミュニティでの扱い、確認日、入手できるかどうかの設定、主張がすでに持つ出典との結びつきの変更・削除、確認済みの出典のタイトル・著者・日付・参照先・置き換え先の変更が、キュレーション提案ではない変更で行われています。" |
| `health.rule_judged` | a reason in that list | "A judgement the change sets (a source link's or the community status's) is judged on a wording that no paragraph of its claim has in the result." | "変更が設定した判断（出典との結びつきまたはコミュニティでの扱い）が、変更後の主張のどの段落にもない文言に対して行われています。" |
| `title.links` | the title of the page that lists the pages linking to a page; `{page}` is its title | "Links to {page} · {wiki} · {product}" | "{page} へのリンク · {wiki} · {product}" |
| `links.heading` | its heading | "Pages that link to {page}" | "{page} にリンクしているページ" |
| `links.missing` | under that heading when no page has the title | "No page has this title yet. These pages link to it." | "このタイトルのページはまだありません。次のページがリンクしています。" |
| `links.go_to` | a link to the page whose backlinks are listed | "Go to {page}" | "{page} を開く" |
| `links.none` | when no page links to the page | "No page links here." | "このページへリンクしているページはありません。" |
| `links.kind_include` | beside a page that includes this one | "Includes this page" | "このページを埋め込んでいます" |
| `links.kind_redirect` | beside a redirect to this page | "Redirects here" | "ここへリダイレクトしています" |
| `links.cut` | under the list when it is cut; `{limit}` is how many are listed | "Only the first {limit} are listed." | "最初の {limit} 件のみ表示しています。" |
| `head.feed_wiki` | the name of the feed of a wiki's changes in a browser's or reader's list; `{wiki}` is the wiki's name | "Recent changes to {wiki}" | "{wiki} の最近の変更" |
| `head.feed_page` | the name of the feed of one page's changes; `{page}` is its title | "Changes to {page}" | "{page} への変更" |
| `head.markdown` | the name of a page's Markdown source in a tool's list; `{page}` is its title | "{page} as Markdown" | "{page}（Markdown）" |
| `head.search` | the name of the search in a browser's list of search engines; `{wiki}` is the wiki's name | "Search {wiki}" | "{wiki} を検索" |
| `problem.change_not_found.title` | the API's problem detail `change-not-found`: the title | "Change not found" | "変更が見つかりません" |
| `problem.change_not_found.detail` | the API's problem detail `change-not-found`: the detail | "This wiki has no change with this id in this view." | "この Wiki のこのビューには、この ID の変更がありません。" |
| `problem.change_not_found.hint` | the API's problem detail `change-not-found`: the hint | "Take the id of a change from the history of a page or from the recent changes." | "変更の ID は、ページの履歴または最近の変更から取ってください。" |
| `problem.moved.title` | the API's problem detail `moved`: the title | "Change has a new id" | "変更に新しい ID が付いています" |
| `problem.moved.detail` | the API's problem detail `moved`: the detail | "The history of this wiki was rebuilt by a permanent removal, and the change with this id has the id given as `id` now." | "この Wiki の履歴は完全削除によって再構築されたため、この ID の変更には現在、`id` に示す ID が付いています。" |
| `problem.moved.hint` | the API's problem detail `moved`: the hint | "Go to the address in `Location` (a client that follows redirects does) and keep the new id instead of the old one." | "`Location` のアドレスへ進み（リダイレクトに従うクライアントは自動で進みます）、古いIDではなく新しいIDを使ってください。" |
| `problem.authentication_required.title` | the API's problem detail `authentication-required`: the title | "Sign-in needed" | "サインインが必要です" |
| `problem.authentication_required.detail` | the API's problem detail `authentication-required`: the detail | "This request carries no credential, and writing needs an account." | "このリクエストには認証情報がなく、書き込みにはアカウントが必要です。" |
| `problem.authentication_required.hint` | the API's problem detail `authentication-required`: the hint | "Send an API token in an Authorization header, as Bearer followed by the token." | "Authorization ヘッダーに、Bearer に続けて API トークンを付けて送ってください。" |
| `problem.invalid_token.title` | the API's problem detail `invalid-token`: the title | "Token not accepted" | "トークンを受け付けられません" |
| `problem.invalid_token.detail` | the API's problem detail `invalid-token`: the detail | "The token in the Authorization header is not one this server accepts: it may be unknown, expired or revoked, or its account may be disabled." | "Authorization ヘッダーのトークンは、このサーバーが受け付けるものではありません。未知、期限切れ、失効済みのいずれか、またはアカウントが無効になっている可能性があります。" |
| `problem.invalid_token.hint` | the API's problem detail `invalid-token`: the hint | "Issue a new token and send that one." | "新しいトークンを発行して、そちらを送ってください。" |
| `problem.forbidden.title` | the API's problem detail `forbidden`: the title | "Not allowed" | "許可されていません" |
| `problem.forbidden.detail` | the API's problem detail `forbidden`: the detail | "This credential may not do this: the account's role in this wiki or the scope the token was issued with does not allow it, or a request made with a session cookie came from another site." | "この認証情報ではこの操作はできません。この Wiki でのアカウントの役割か、トークンの発行時のスコープが許可していないか、セッション Cookie を伴うリクエストが別のサイトから送られています。" |
| `problem.forbidden.hint` | the API's problem detail `forbidden`: the hint | "Ask a maintainer of the wiki for the role, or use a token issued with a wider scope." | "Wiki のメンテナーに役割を依頼するか、より広いスコープで発行したトークンを使ってください。" |
| `problem.base_required.title` | the API's problem detail `base-required`: the title | "Base needed" | "基準が必要です" |
| `problem.base_required.detail` | the API's problem detail `base-required`: the detail | "A write names the state it was written against, and this request has no If-Match header." | "書き込みは、書いた時点の状態を示す必要がありますが、このリクエストには If-Match ヘッダーがありません。" |
| `problem.base_required.hint` | the API's problem detail `base-required`: the hint | "Send the ETag of the proposal's revision as If-Match; for a new proposal, send the state id of the view's tip." | "If-Match に提案の修正版の ETag を付けて送ってください。新しい提案では、ビューの最新の状態 ID を送ってください。" |
| `problem.stale_base.title` | the API's problem detail `stale-base`: the title | "The base is out of date" | "基準が古くなっています" |
| `problem.stale_base.detail` | the API's problem detail `stale-base`: the detail | "What this write was made against is no longer the current state: someone else got there first. Nothing was recorded." | "この書き込みの基準は、もう現在の状態ではありません。先に別の操作がありました。何も記録されていません。" |
| `problem.stale_base.hint` | the API's problem detail `stale-base`: the hint | "Read the current state, check your change against it, and send again with the current value in If-Match. This problem carries that value." | "現在の状態を読み、編集内容を照らし合わせてから、If-Match に現在の値を付けて送り直してください。この問題の応答にその値が含まれています。" |
| `problem.invalid_body.title` | the API's problem detail `invalid-body`: the title | "Body not accepted" | "本文を受け付けられません" |
| `problem.invalid_body.detail` | the API's problem detail `invalid-body`: the detail | "The body is not a JSON object of the shape this endpoint takes: the member {member} is missing, repeated, unknown or has a value it may not have." | "本文が、このエンドポイントが受け付ける形の JSON オブジェクトではありません。メンバー {member} がないか、重複しているか、未知であるか、許されない値になっています。" |
| `problem.invalid_body.hint` | the API's problem detail `invalid-body`: the hint | "Send the members the description of this endpoint lists, and no others." | "このエンドポイントの説明にあるメンバーだけを送ってください。" |
| `problem.body_too_large.title` | the API's problem detail `body-too-large`: the title | "Body too large" | "本文が大きすぎます" |
| `problem.body_too_large.detail` | the API's problem detail `body-too-large`: the detail | "The body is larger than this endpoint takes: at most {limit} bytes. Nothing was read of it." | "本文が、このエンドポイントの受け付ける大きさ（最大 {limit} バイト）を超えています。内容は読み込まれていません。" |
| `problem.body_too_large.hint` | the API's problem detail `body-too-large`: the hint | "Send less: split the change, or shorten the text." | "送る量を減らしてください。内容を分けるか、テキストを短くします。" |
| `problem.unsupported_media_type.title` | the API's problem detail `unsupported-media-type`: the title | "Not sent as JSON" | "JSON として送られていません" |
| `problem.unsupported_media_type.detail` | the API's problem detail `unsupported-media-type`: the detail | "The body must be JSON, sent with the content type application/json." | "本文は JSON で、コンテンツタイプ application/json で送る必要があります。" |
| `problem.unsupported_media_type.hint` | the API's problem detail `unsupported-media-type`: the hint | "Set the Content-Type header to application/json." | "Content-Type ヘッダーを application/json にしてください。" |
| `problem.unacceptable.title` | the API's problem detail `unacceptable`: the title | "Not acceptable as sent" | "このままでは受け付けられません" |
| `problem.unacceptable.detail` | the API's problem detail `unacceptable`: the detail | "{explanation}" | "{explanation}" |
| `problem.unacceptable.hint` | the API's problem detail `unacceptable`: the hint | "Correct what the reason names and send again. Nothing was recorded." | "reason が示す点を直して、もう一度送ってください。何も記録されていません。" |
| `problem.not_in_this_state.title` | the API's problem detail `not-in-this-state`: the title | "Not possible now" | "今はできません" |
| `problem.not_in_this_state.detail` | the API's problem detail `not-in-this-state`: the detail | "This cannot be done while the proposal is {state}." | "提案が「{state}」の状態の間は、これはできません。" |
| `problem.not_in_this_state.hint` | the API's problem detail `not-in-this-state`: the hint | "Read the proposal: what is possible depends on its state." | "提案を読んでください。できることは提案の状態によって決まります。" |
| `problem.already_decided.title` | the API's problem detail `already-decided`: the title | "Already decided" | "すでに判断しています" |
| `problem.already_decided.detail` | the API's problem detail `already-decided`: the detail | "You have decided on this revision already, and a decision is not changed." | "この修正版にはすでに判断を出しており、判断は変更できません。" |
| `problem.already_decided.hint` | the API's problem detail `already-decided`: the hint | "Decide again on the next revision, when there is one." | "次の修正版ができたら、そのときにあらためて判断してください。" |
| `problem.own_proposal.title` | the API's problem detail `own-proposal`: the title | "Your own proposal" | "自分の提案です" |
| `problem.own_proposal.detail` | the API's problem detail `own-proposal`: the detail | "A proposer cannot approve or ask for changes on their own proposal." | "提案者は、自分の提案を承認したり、修正を求めたりすることはできません。" |
| `problem.own_proposal.hint` | the API's problem detail `own-proposal`: the hint | "Ask a reviewer to decide on it. You can still comment on your own proposal." | "ほかのレビュアーに判断を依頼してください。自分の提案にコメントすることはできます。" |
| `problem.refused_limit.title` | the API's problem detail `refused-limit`: the title | "Refused: a limit" | "拒否: 上限に達しました" |
| `problem.refused_limit.detail` | the API's problem detail `refused-limit`: the detail | "A limit was reached: {limit}. The members allowed, current and asked give the numbers, and reset says when it will be possible again." | "上限に達しました: {limit}。allowed、current、asked の各メンバーが数を示し、reset がまた可能になる時刻を示します。" |
| `problem.refused_limit.hint` | the API's problem detail `refused-limit`: the hint | "Where waiting helps, Retry-After says how long. Otherwise close a proposal of yours, or ask for less." | "待てば解消する場合は Retry-After が待つ秒数を示します。そうでない場合は、ご自身の提案を閉じるか、求める量を減らしてください。" |
| `problem.busy.title` | the API's problem detail `busy`: the title | "The wiki is busy" | "Wiki は混み合っています" |
| `problem.busy.detail` | the API's problem detail `busy`: the detail | "Another act on this wiki is running or waiting. Acts ahead of this one: {waiting}. Nothing was done." | "この Wiki では別の操作が実行中または待機中で、この操作の前に {waiting} 件あります。何も行われていません。" |
| `problem.busy.hint` | the API's problem detail `busy`: the hint | "Send it again after the time Retry-After gives." | "Retry-After が示す時間のあとで、もう一度送ってください。" |
| `problem.backup.detail` | the API's problem detail `busy` with the reason `backed-up`: the detail, in place of the general one | "This wiki is being backed up; try again in a moment. Nothing was done." | "この Wiki はバックアップ中です。しばらくしてからもう一度お試しください。何も行われていません。" |
| `problem.maintenance.detail` | the API's problem detail `busy` with the reason `maintenance`: a permanent removal has the wiki (RFC 013 D-11) | "This wiki is under maintenance; try again later. Nothing was done." | "この Wiki はメンテナンス中です。しばらくしてからもう一度お試しください。何も行われていません。" |
| `problem.keys_missing.detail` | the API's problem detail `unavailable` with the reason `keys-missing`: the detail, for a wiki whose key records are missing (RFC 012 D-6); the contributor's sentence, never the operator's | "This wiki cannot take changes until the person who runs it restores its keys. Nothing was done." | "この Wiki は、運営している人が鍵を復元するまで、変更を受け付けられません。何も行われていません。" |
| `problem.keys_missing.hint` | the API's problem detail `unavailable` with the reason `keys-missing`: the hint, in place of the general one (which says to try again; here only the person who runs the wiki mends it, and the answer has no `Retry-After`) | "The person who runs this wiki has to restore its keys. Sending the request again does not help until they have." | "この Wiki を運営している人が鍵を復元する必要があります。復元されるまで、同じリクエストをもう一度送っても結果は変わりません。" |
| `problem.needs_recovery.title` | the API's problem detail `needs-recovery`: the title | "The wiki needs recovery" | "Wiki の復旧が必要です" |
| `problem.needs_recovery.detail` | the API's problem detail `needs-recovery`: the detail | "A write to this wiki did not finish. The wiki accepts no more changes until recovery has looked at it, and reading still works." | "この Wiki への書き込みが完了しませんでした。復旧処理で確認されるまで、Wiki は新しい変更を受け付けません。読み取りはできます。" |
| `problem.needs_recovery.hint` | the API's problem detail `needs-recovery`: the hint | "Tell the person who runs this server. This request did nothing." | "このサーバーの管理者にお知らせください。このリクエストでは何も行われていません。" |
| `problem.overlap.title` | the API's problem detail `overlap`: the title | "Changes overlap" | "変更が重なっています" |
| `problem.overlap.detail` | the API's problem detail `overlap`: the detail | "Stopped: the proposal and the wiki changed the same places, {overlaps} of them. The proposal now needs a revision, and the wiki is as it was." | "受け入れを停止しました。提案と Wiki が同じ箇所（{overlaps} 件）を変更していました。提案は「修正が必要」の状態になり、Wiki は変わっていません。" |
| `problem.overlap.hint` | the API's problem detail `overlap`: the hint | "Read the overlap on the proposal, write a revision that takes both texts into account, and send it." | "提案に記録された重なりを読み、両方のテキストを踏まえた新しい修正版を書いて送ってください。" |
| `problem.nothing_to_change.title` | the API's problem detail `nothing-to-change`: the title | "Nothing to change" | "変更するものがありません" |
| `problem.nothing_to_change.detail` | the API's problem detail `nothing-to-change`: the detail | "The wiki already has everything this revision asks for." | "この修正版が求める内容は、すでに Wiki にあります。" |
| `problem.nothing_to_change.hint` | the API's problem detail `nothing-to-change`: the hint | "Decline or withdraw the proposal, or revise it." | "提案を見送るか取り下げるか、修正してください。" |
| `problem.acceptance_in_progress.title` | the API's problem detail `acceptance-in-progress`: the title | "Acceptance already underway" | "受け入れがすでに進行中です" |
| `problem.acceptance_in_progress.detail` | the API's problem detail `acceptance-in-progress`: the detail | "An earlier acceptance of this revision has not finished." | "この修正版に対する以前の受け入れが、まだ完了していません。" |
| `problem.acceptance_in_progress.hint` | the API's problem detail `acceptance-in-progress`: the hint | "Wait and ask again. Recovery settles it if the earlier one was interrupted." | "しばらく待ってから、もう一度お試しください。以前の受け入れが中断されていた場合は、復旧処理で解決されます。" |
| `problem.acceptance_failed.title` | the API's problem detail `acceptance-failed`: the title | "Acceptance failed" | "受け入れに失敗しました" |
| `problem.acceptance_failed.detail` | the API's problem detail `acceptance-failed`: the detail | "The change was not made: {word}. The proposal stays open and the history is as it was." | "変更は行われませんでした: {word}。提案は開いたままで、履歴は変わっていません。" |
| `problem.acceptance_failed.hint` | the API's problem detail `acceptance-failed`: the hint | "Try again, or tell the person who runs this server." | "もう一度お試しになるか、このサーバーの管理者にお知らせください。" |
| `problem.signing_not_configured.title` | the API's problem detail `signing-not-configured`: the title | "Signing is not set up" | "署名が設定されていません" |
| `problem.signing_not_configured.detail` | the API's problem detail `signing-not-configured`: the detail | "This server is not set up to sign changes into the history, so it takes no proposal into the history; reading, proposing and commenting still work." | "このサーバーは変更に署名して履歴に記録する設定になっていないため、提案を履歴に取り込めません。読み取り、提案、コメントはできます。" |
| `problem.signing_not_configured.hint` | the API's problem detail `signing-not-configured`: the hint | "Tell the person who runs this server. This request did nothing." | "このサーバーの管理者にお知らせください。このリクエストでは何も行われていません。" |
| `problem.retirement_unfinished.title` | the API's problem detail `retirement-unfinished`: the title | "A change to the wiki's keys is not finished" | "Wiki の鍵の更新作業が完了していません" |
| `problem.retirement_unfinished.detail` | the API's problem detail `retirement-unfinished`: the detail | "A change to this wiki's keys is not finished, so nothing new can be signed into its history until the person who runs this wiki finishes or gives up a change to its keys. The change was not made, and the proposal is kept." | "この Wiki の鍵の更新作業が完了していないため、この Wiki を運営している人がその作業を完了するか取りやめるまで、履歴に新しく署名することはできません。変更は行われておらず、提案はそのまま保たれています。" |
| `problem.retirement_unfinished.hint` | the API's problem detail `retirement-unfinished`: the hint | "Tell the person who runs this wiki. When they have finished or given up the change, accept the proposal again." | "この Wiki を運営している人にお知らせください。完了または取りやめになったら、もう一度この提案を受け入れてください。" |
| `title.inbox` | the title of the inbox | "Inbox · {product}" | "受信箱 · {product}" |
| `inbox.heading` | the heading of the inbox | "Inbox" | "受信箱" |
| `inbox.intro` | under the heading of the inbox | "What has happened to your proposals and to the pages you follow, newest first." | "あなたの提案と、フォローしているページに起きたことを、新しい順に表示します。" |
| `inbox.none` | shown instead of the list when nothing has happened that involves the reader | "Nothing has happened yet that involves you." | "あなたに関わる出来事はまだありません。" |
| `inbox.new` | a mark before an event that has not been read | "New" | "新着" |
| `inbox.mark_all_read` | the button under the list of events | "Mark everything as read" | "すべて既読にする" |
| `inbox.someone` | in an event, in place of the name of a person who is not known | "Someone" | "だれか" |
| `inbox.event_reviewed` | an event; `{person}` is who reviewed, `{proposal}` the proposal (a link), `{wiki}` the wiki | "{person} reviewed your proposal {proposal} in {wiki}." | "{person} が {wiki} のあなたの提案 {proposal} をレビューしました。" |
| `inbox.event_accepted` | an event; `{proposal}` is the proposal (a link), `{wiki}` the wiki | "Your proposal {proposal} in {wiki} was accepted and signed into the history." | "{wiki} のあなたの提案 {proposal} は受け入れられ、署名されて履歴に記録されました。" |
| `inbox.event_declined` | an event; `{person}` is who declined | "{person} declined your proposal {proposal} in {wiki}." | "{person} が {wiki} のあなたの提案 {proposal} を見送りました。" |
| `inbox.event_declined_by_moderation` | an event: a hiding by moderation declined the proposal; **no person is named**; `{category}` is why it was hidden | "Moderation declined your proposal {proposal} in {wiki} ({category})." | "モデレーションにより、{wiki} のあなたの提案 {proposal} が見送られました（{category}）。" |
| `inbox.event_declined_by_moderation_no_category` | the same, when the hiding is no longer in force and its category is not told | "Moderation declined your proposal {proposal} in {wiki}." | "モデレーションにより、{wiki} のあなたの提案 {proposal} が見送られました。" |
| `inbox.event_needs_revision` | an event; `{person}` is who asked | "{person} asked for a revision of your proposal {proposal} in {wiki}." | "{person} が {wiki} のあなたの提案 {proposal} の修正を依頼しました。" |
| `inbox.event_withdrawn` | an event, for the people who held the proposal; `{person}` is who took it back | "{person} withdrew the proposal {proposal} in {wiki}." | "{person} が {wiki} の提案 {proposal} を取り下げました。" |
| `inbox.event_withdrawn_account_deleted` | an event, for the people who held the proposal; no actor: the operator's own step, made when the author's account was deleted | "The proposal {proposal} in {wiki} was withdrawn when its author's account was deleted." | "{wiki} の提案 {proposal} は、作成者のアカウントが削除されたため取り下げられました。" |
| `inbox.event_withdrawn_by_operator` | an event, for the people who held the proposal, when the proposal's author is hidden: it says only that the operator withdrew it, so the author is not told apart by the reason (RM-N13) | "The proposal {proposal} in {wiki} was withdrawn by the person who runs this server." | "{wiki} の提案 {proposal} は、このサーバーの管理者が取り下げました。" |
| `inbox.event_superseded` | an event; `{person}` is who put a later proposal in its place | "{person} replaced your proposal {proposal} in {wiki} with a later one." | "{person} が {wiki} のあなたの提案 {proposal} を、あとの提案に置き換えました。" |
| `inbox.event_replied` | an event; `{person}` is who commented | "{person} commented in the discussion of {proposal} in {wiki}." | "{person} が {wiki} の {proposal} のディスカッションにコメントしました。" |
| `inbox.event_mentioned` | an event; `{person}` is who wrote the comment | "{person} mentioned you in the discussion of {proposal} in {wiki}." | "{person} が {wiki} の {proposal} のディスカッションであなたに言及しました。" |
| `inbox.event_watched` | an event; `{proposal}` is the proposal the change came from (a link) | "A page you follow in {wiki} changed. The change came from the proposal {proposal}." | "{wiki} でフォローしているページが変更されました。変更のもとになった提案は {proposal} です。" |
| `inbox.event_unreadable` | an event about something the reader may not read any more | "Something happened that involves you, in a wiki you can no longer read." | "あなたに関わる出来事がありましたが、その Wiki はもう読むことができません。" |
| `inbox.account_heading` | the heading of the page that says an account is needed (the inbox, and following a page) | "An account is needed" | "アカウントが必要です" |
| `inbox.account_body` | its sentence, on the inbox | "Your inbox belongs to an account. Sign in to see what has happened to your proposals and to the pages you follow." | "受信箱を使うにはアカウントが必要です。サインインすると、あなたの提案やフォローしているページに起きたことを確認できます。" |
| `inbox.following_heading` | the heading of the list of what the reader follows, on the inbox | "Pages you follow" | "フォローしているページ" |
| `inbox.following_none` | shown instead of that list when it is empty | "You do not follow any page yet." | "フォローしているページはまだありません。" |
| `inbox.following_page` | an item of that list; `{page}` is the page's title (a link), `{wiki}` the wiki | "{page} in {wiki}" | "{wiki} の {page}" |
| `inbox.following_namespace` | an item of that list; `{page}` is the title the pages are under (a link), `{wiki}` the wiki | "The pages under {page} in {wiki}" | "{wiki} の {page} の下にあるページ" |
| `inbox.unfollow` | the label of the button beside an item of that list; `{what}` is the item in words | "Stop following {what}" | "{what} のフォローをやめる" |
| `watch.heading_followed` | the heading of the answer to following a page | "Following" | "フォロー中" |
| `watch.heading_stopped` | the heading of the answer to stopping | "No longer following" | "フォローをやめました" |
| `watch.heading_full` | the heading of the answer when the reader follows as many as they may | "You follow as many as you can" | "フォロー数が上限に達しています" |
| `watch.page_followed` | the answer to following a page; `{title}` is its title | "You follow the page {title}. When a change to it is signed into the history, you will be told in your inbox." | "ページ「{title}」をフォローしました。このページへの変更が署名されて履歴に記録されると、受信箱でお知らせします。" |
| `watch.namespace_followed` | the answer to following the pages under a title; `{title}` is the title | "You follow the pages under {title}. When a change to one of them is signed into the history, you will be told in your inbox." | "「{title}」の下にあるページをフォローしました。それらへの変更が署名されて履歴に記録されると、受信箱でお知らせします。" |
| `watch.page_stopped` | the answer to stopping following a page; `{title}` is its title | "You no longer follow the page {title}." | "ページ「{title}」のフォローをやめました。" |
| `watch.namespace_stopped` | the answer to stopping following the pages under a title | "You no longer follow the pages under {title}." | "「{title}」の下にあるページのフォローをやめました。" |
| `watch.account_body` | the sentence under the heading that says an account is needed, when the reader tried to follow a page | "Following a page belongs to an account. Sign in, then follow the page again." | "ページのフォローにはアカウントが必要です。サインインしてから、もう一度フォローしてください。" |
| `watch.full_body` | its sentence, when the reader follows as many pages as they may | "You follow as many pages as you can. Stop following one of them, then try again." | "フォローできるページの数の上限に達しています。どれかのフォローをやめてから、もう一度お試しください。" |
| `watch.back` | a link back to the page that was followed; `{title}` is its title | "Back to {title}" | "{title} に戻る" |
| `watch.to_inbox` | a link to the inbox | "Your inbox" | "受信箱を開く" |
| `changes.filter_minor` | the label of the choice that shows, hides or isolates the minor changes, on the recent changes | "Minor changes" | "軽微な変更" |
| `changes.active_minor_hide` | in the list of filters in use, on the recent changes | "Minor changes are hidden" | "軽微な変更は表示していません" |
| `changes.active_minor_only` | in the list of filters in use, on the recent changes | "Only minor changes" | "軽微な変更のみ" |
| `changes.minor_label` | a mark on a change that was proposed as minor | "Minor change" | "軽微な変更" |
| `changes.no_effect_label` | a mark in the list of changes on a change a permanent removal left with nothing to do | "No effect since the history was rebuilt" | "履歴の再構築以降、影響なし" |
| `changes.machine_assisted` | a mark on a change that was proposed as machine-assisted; `{person}` is who accepted it and answers for it | "Machine-assisted content, accepted by {person}" | "自動化ツールの補助によるコンテンツ（受け入れた人: {person}）" |
| `changes.machine_assisted_only` | the same mark, when nobody who accepted it is known | "Machine-assisted content" | "自動化ツールの補助によるコンテンツ" |
| `wiki.nav_proposals` | in the wiki's navigation: the link to its proposals | "Proposals" | "提案" |
| `page.propose_change` | under a page: the link to the form that proposes a change to the page | "Propose a change" | "変更を提案する" |
| `page.propose_part` | under a page: the link to the choice of a section or part to propose a change to | "Propose a change to a section or a part" | "セクションや一部分への変更を提案する" |
| `page.discussion` | under a page: the link to the page's discussion | "Discussion" | "ディスカッション" |
| `propose.new_page_link` | on the page for a title that has no page: the link to the form that proposes the page | "Propose this page" | "このページの作成を提案する" |
| `state.draft` | the label of a proposal that has not been sent for review; only its author sees it | "Draft" | "下書き" |
| `state.held` | the label of a proposal sent for review and not yet decided | "Held for review" | "レビュー待ちで保持中" |
| `state.needs_revision` | the label of a proposal sent back to its proposer | "Needs a revision" | "修正が必要" |
| `state.accepted` | the label of a proposal that was taken into the history | "Accepted" | "受け入れ済み" |
| `state.declined` | the label of a proposal that was not taken into the history | "Declined" | "見送り済み" |
| `state.withdrawn` | the label of a proposal its proposer took back | "Withdrawn" | "取り下げ済み" |
| `state.superseded` | the label of a proposal that a later proposal replaced | "Superseded" | "置き換え済み" |
| `state_note.draft` | under the label of a draft | "A draft. Only the person who started it can see it, and nobody has been asked to review it." | "下書きです。始めた本人だけが閲覧できます。まだ誰にもレビューを依頼していません。" |
| `state_note.held` | under the label of a proposal held for review | "The wiki service holds this proposal for review. Nothing becomes part of a page until someone who is allowed to takes the proposal into the history." | "Wiki サービスはこの提案をレビュー待ちとして保持しています。権限のある人が提案を履歴に取り込むまで、ページには何も反映されません。" |
| `state_note.needs_revision` | under the label of a proposal that needs a revision; `{author}` is its proposer | "This proposal needs a revision from {author} before it can be taken into the history." | "この提案は、履歴に取り込む前に {author} による修正が必要です。" |
| `state_note.accepted` | under the label of an accepted proposal | "Accepted: someone who is allowed to took this proposal into the history." | "受け入れ済み: 権限のある人がこの提案を履歴に取り込みました。" |
| `state_note.declined` | under the label of a declined proposal | "Declined: someone who is allowed to decided not to take this proposal into the history." | "見送り済み: 権限のある人が、この提案を履歴に取り込まないと判断しました。" |
| `state_note.withdrawn` | under the label of a withdrawn proposal | "Withdrawn by its proposer. It is kept here for the record." | "提案者が取り下げました。記録として残してあります。" |
| `state_note.superseded` | under the label of a superseded proposal | "Superseded: a later proposal takes its place." | "置き換え済み: 後から出された提案がこの提案に代わります。" |
| `proposal.superseded_by` | on a superseded proposal; `{proposal}` links to the one that replaced it | "It was replaced by {proposal}." | "{proposal} に置き換えられました。" |
| `proposal.another` | the name of a proposal the reader may not see, in a link to it | "another proposal" | "別の提案" |
| `proposal.reason_declined` | on a declined proposal: who declined it and why | "{person} declined this proposal. Reason: {reason}" | "{person} がこの提案を見送りました。理由: {reason}" |
| `proposal.reason_declined_by_moderation` | on a proposal that a hiding by moderation declined: **no person is named** and the words the moderator wrote are not shown; `{category}` is why it was hidden | "Moderation declined this proposal ({category})." | "モデレーションにより、この提案は見送られました（{category}）。" |
| `proposal.reason_withdrawn` | on a withdrawn proposal: who took it back and why | "{person} withdrew this proposal. Reason: {reason}" | "{person} がこの提案を取り下げました。理由: {reason}" |
| `proposal.reason_asked` | on a proposal sent back: who asked for a revision and why | "{person} asked for a revision. Reason: {reason}" | "{person} が修正を求めました。理由: {reason}" |
| `proposal.reason_account_deleted` | on a proposal the operator withdrew because its author's account was deleted: no person is named and there is no reason text | "This proposal was withdrawn when its author's account was deleted." | "この提案は、作成者のアカウントが削除されたため取り下げられました。" |
| `proposal.reason_withdrawn_by_operator` | on a proposal the operator withdrew whose author is hidden: it does not say why (RM-N13) | "This proposal was withdrawn by the person who runs this server." | "この提案は、このサーバーの管理者が取り下げました。" |
| `outcome.signed` | the outcome of an acceptance that is in the history | "Signed into the history" | "署名して履歴に記録済み" |
| `outcome.overlap` | the outcome of an acceptance that stopped because the same text was changed twice | "Stopped: changes overlap" | "停止: 変更が重なっています" |
| `outcome.not_allowed` | the outcome of an act the visitor's role does not include; also the heading of that refusal | "Not allowed" | "許可されていません" |
| `outcome.busy` | the outcome of an acceptance that found the wiki busy | "The wiki is busy" | "Wiki は混み合っています" |
| `outcome.backup` | the outcome of an act that found the wiki being backed up (RFC 012 D-1: the wiki's write lease is held by a backup, for the time it takes to copy the wiki locally); also the heading of that refusal | "This wiki is being backed up" | "この Wiki はバックアップ中です" |
| `outcome.maintenance` | the outcome of an act that found the wiki under a permanent removal (RFC 013 D-11: its marker stands, or the removal holds the write lease); also the heading of that refusal | "This wiki is under maintenance" | "この Wiki はメンテナンス中です" |
| `outcome.keys_missing` | the outcome of an act that found the wiki without its key records (RFC 012 D-6); also the heading of that refusal | "This wiki cannot take changes until the person who runs it restores its keys" | "この Wiki は、運営している人が鍵を復元するまで、変更を受け付けられません" |
| `outcome.recovery` | the outcome of an acceptance on a wiki that is being checked after an interruption | "The wiki needs recovery" | "Wiki の復旧が必要です" |
| `outcome.refused` | the outcome of an act a limit refused; `{limit}` names the limit | "Refused: {limit}" | "拒否: {limit}" |
| `outcome.refused_heading` | the heading of the page that says a limit refused an act | "Refused" | "拒否されました" |
| `outcome_note.signed` | under the outcome signed into the history | "The proposal is part of the history now." | "提案は履歴に取り込まれました。" |
| `outcome_note.overlap` | under the outcome stopped: changes overlap | "Another change touched the same text. Nothing was changed. The proposer is asked for a revision, and both texts are shown on the proposal." | "同じ箇所に別の変更が入っていました。何も変更していません。提案者に修正をお願いし、両方の文面を提案のページに表示します。" |
| `outcome_note.not_allowed` | under the outcome not allowed, for an acceptance | "Your role in this wiki does not include accepting proposals. Nothing was changed." | "この Wiki でのあなたの役割には、提案を受け入れる権限がありません。何も変更していません。" |
| `outcome_note.busy` | under the outcome the wiki is busy | "Another change is being signed into the history. Nothing was changed; try again in a moment." | "別の変更を履歴に記録している最中です。何も変更していません。しばらくしてからもう一度お試しください。" |
| `outcome_note.busy_depth` | under that: how many acceptances wait before this one; `{count}` is the number | "One acceptance is waiting ahead of yours." / "{count} acceptances are waiting ahead of yours." | "あなたの前に {count} 件の受け入れが待っています。" |
| `outcome_note.backup` | under the outcome the wiki is being backed up | "Nothing was changed. The backup takes a moment; send the change again when it is done." | "何も変更していません。バックアップは短時間で終わります。終わってから、もう一度送信してください。" |
| `outcome_note.maintenance` | under the outcome the wiki is under maintenance | "Nothing was changed. The person who runs this wiki is doing maintenance on it; send the change again later." | "何も変更していません。この Wiki を運営している人がメンテナンスを行っています。しばらくしてから、もう一度送信してください。" |
| `outcome_note.keys_missing` | under the outcome the wiki cannot take changes until its keys are restored | "Nothing was changed. Tell the person who runs this wiki." | "何も変更していません。この Wiki を運営している人にお知らせください。" |
| `outcome_note.recovery` | under the outcome the wiki needs recovery | "The wiki is being checked after an interruption. It can be read, but nothing can be changed until the check is done." | "Wiki は中断後の確認を行っています。読むことはできますが、確認が終わるまで変更はできません。" |
| `outcome.unchanged_refused` | the outcome of an acceptance the history refused as it was prepared; nothing was changed | "Not signed: the history refused it" | "署名されませんでした: 履歴が受け付けませんでした" |
| `outcome_note.unchanged_refused` | under the outcome not signed: the history refused it | "The history did not accept this change as it was prepared. Nothing was changed, and the proposal is still held for review." | "履歴は、用意された変更をそのままでは受け付けませんでした。何も変更しておらず、提案はレビュー待ちで保持されたままです。" |
| `outcome.knowledge_invalid` | the outcome of an acceptance refused before signing because a claim or source file in the proposal is not acceptable; nothing was changed | "Not signed: a claim or source file is not acceptable" | "署名されませんでした: 主張または出典のファイルを受け付けられません" |
| `outcome_note.knowledge_invalid` | under that outcome | "A claim or source file in this proposal is not in the form the wiki reads, or the change would leave another file pointing at something that is not there. Nothing was changed, and the proposal is still held for review. Correct the file and accept again." | "この提案の主張または出典のファイルが、Wiki の読める形式になっていません。または、この変更によって、別のファイルが存在しないものを指すことになります。何も変更しておらず、提案はレビュー待ちで保持されたままです。ファイルを直してから、もう一度受け入れてください。" |
| `outcome.too_large` | the outcome of an acceptance that needed more memory than one signing may use | "Too large to sign now" | "大きすぎて今は署名できません" |
| `outcome_note.too_large` | under the outcome too large to sign now | "This change needs more memory than one signing may use. Nothing was changed, and the proposal is still held for review." | "この変更の署名には、1 回の署名で使える量を超えるメモリが必要です。何も変更しておらず、提案はレビュー待ちで保持されたままです。" |
| `outcome.retirement_unfinished` | the outcome of an acceptance the signer refused because a change to the wiki's keys (a key retirement) was begun and is not finished; nothing was changed | "Not signed: a change to this wiki's keys is not finished" | "署名されませんでした: この Wiki の鍵の更新作業が完了していません" |
| `outcome_note.retirement_unfinished` | under that outcome; the person who runs this wiki finishes or gives up the change | "A change to this wiki's keys is not finished, so nothing new can be signed into its history until the person who runs this wiki finishes or gives up a change to its keys. Nothing was changed, and the proposal is kept. Tell that person; once it is finished or given up, accept the proposal again." | "この Wiki の鍵の更新作業が完了していないため、この Wiki を運営している人がその作業を完了するか取りやめるまで、履歴に新しく署名することはできません。何も変更しておらず、提案はそのまま保たれています。その人にお知らせください。完了または取りやめになったら、もう一度この提案を受け入れてください。" |
| `outcome.history_blocked` | the outcome of an acceptance refused because the wiki's history was changed outside the wiki, so that nothing can be signed into it until it is repaired; nothing was changed | "Not signed: this wiki's history cannot take changes now" | "署名されませんでした: この Wiki の履歴は現在、変更を受け付けられません" |
| `outcome_note.history_blocked` | under that outcome | "The history was changed outside the wiki, so nothing new can be signed into it until the person who runs this wiki repairs it. Nothing was changed, and the proposal is kept. Tell that person; once it is repaired, accept the proposal again." | "この Wiki の履歴が Wiki を通さずに変更されたため、運営している人が修復するまで、履歴に新しく署名することはできません。何も変更しておらず、提案はそのまま保たれています。その人にお知らせください。修復されたら、もう一度この提案を受け入れてください。" |
| `outcome.view_closed` | the outcome of an acceptance into a view that was closed outside the wiki, which takes no more changes; nothing was changed | "Not signed: this view was closed outside the wiki" | "署名されませんでした: このビューは Wiki を通さずに閉じられています" |
| `outcome_note.view_closed` | under that outcome | "This view was closed outside the wiki, so no more changes can be signed into it. Nothing was changed, and the proposal is kept. Tell the person who runs this wiki." | "このビューは Wiki を通さずに閉じられたため、これ以上の変更に署名することはできません。何も変更しておらず、提案はそのまま保たれています。この Wiki を運営している人にお知らせください。" |
| `outcome.history_frozen` | the outcome of an acceptance on a wiki that retired a key while the server runs prikk 0.66.0 or later, which writes nothing on that history; nothing was changed (transitional, until inklkunn 0.8.0) | "Not signed: this wiki cannot take changes right now" | "署名されませんでした: この Wiki は現在、変更を受け付けられません" |
| `outcome_note.history_frozen` | under that outcome | "Nothing was changed, and the proposal is kept. Tell the person who runs this wiki; once they have put it right, accept the proposal again." | "何も変更しておらず、提案はそのまま保たれています。この Wiki を運営している人にお知らせください。対応が済んだら、もう一度この提案を受け入れてください。" |
| `outcome.unavailable` | the outcome of an acceptance that could not be done now, before anything was changed | "Could not be done now" | "今は実行できません" |
| `outcome_note.unavailable` | under the outcome could not be done now | "The records or the history could not be used just now. Nothing was changed. Try again in a little while; if it keeps happening, tell the person who runs this server." | "記録または履歴を利用できませんでした。何も変更していません。しばらくしてからもう一度お試しください。何度も起きる場合は、このサーバーの管理者にお知らせください。" |
| `outcome.in_progress` | the outcome of an acceptance of a revision whose earlier acceptance has not finished | "This revision is being signed" | "この修正版は署名の最中です" |
| `outcome_note.in_progress` | under the outcome this revision is being signed | "An earlier attempt to take this revision into the history has not finished. Nothing was done now. Wait a little and read the proposal again." | "この修正版を履歴に取り込もうとした前回の操作が、まだ終わっていません。今回は何も行っていません。しばらく待ってから、提案をもう一度開いてください。" |
| `outcome.nothing_to_change` | the outcome of an acceptance whose changes the history already has | "Nothing to change" | "変更するものがありません" |
| `outcome_note.nothing_to_change` | under the outcome nothing to change | "The history already has everything this proposal asks for. Nothing was changed." | "この提案が求める内容は、すでに履歴に入っています。何も変更していません。" |
| `outcome.store` | the outcome of an acceptance when the records failed and it is not known whether the change is in the history | "The result is not certain" | "結果は不明です" |
| `outcome_note.store` | under the outcome the result is not certain | "The records could not be used while the change was being taken in. It may or may not be in the history now: read the history before you try again, and tell the person who runs this server." | "変更を取り込む途中で、記録を利用できなくなりました。変更が履歴に入ったかどうかは分かりません。もう一度試す前に履歴を確認し、このサーバーの管理者にお知らせください。" |
| `accept.heading` | the heading of the page that answers the Accept button in a build that does not serve accepting (the shipped server always does; a build without an acceptor, as the tests make one, says this) | "Accepting is not available in this build" | "このビルドでは受け入れを利用できません" |
| `accept.not_served` | on that page | "This build of the server does not take proposals into the history." | "このサーバーのビルドは、提案を履歴に取り込みません。" |
| `accept.not_served_kept` | on that page | "The proposal stays held for review and nothing was changed." | "提案はレビュー待ちで保持されたままで、何も変更していません。" |
| `accept.not_served_note` | beside the Accept button, in such a build | "Accepting is not available on this server." | "このサーバーでは、受け入れを利用できません。" |
| `accept.unconfigured_heading` | the heading of the page that answers the Accept button when the server was started without the means to sign | "Accepting is not set up on this server" | "このサーバーでは受け入れが設定されていません" |
| `accept.unconfigured` | on that page: the one sentence | "This server is not set up to sign changes into the history, so nothing was changed and the proposal stays held for review; tell the person who runs this server." | "このサーバーは変更に署名して履歴に記録する設定になっていないため、何も変更しておらず、提案はレビュー待ちで保持されたままです。このサーバーの管理者にお知らせください。" |
| `accept.unconfigured_note` | beside the Accept button, on such a server | "Accepting is not set up on this server." | "このサーバーでは、受け入れが設定されていません。" |
| `overlap.heading` | the heading of the section of a proposal that needs a revision because it overlaps the wiki's current text | "Where the changes overlap" | "変更が重なっている箇所" |
| `overlap.intro` | under that heading | "The wiki's current text and this proposal both changed the places below. Nothing was changed. Revise the proposal with both texts in front of you." | "Wiki の現在の文面とこの提案が、下の箇所をどちらも変更しています。何も変更していません。両方の文面を見ながら、提案を修正してください。" |
| `overlap.caption` | the caption of the table of overlapping places | "Places changed both in the wiki and in this proposal" | "Wiki と提案の両方で変更された箇所" |
| `overlap.col_where` | a column heading of that table: the page and the place | "Where" | "場所" |
| `overlap.col_theirs` | a column heading of that table: the wiki's text now | "In the wiki now" | "Wiki の現在の文面" |
| `overlap.col_ours` | a column heading of that table: the proposal's text | "In this proposal" | "この提案の文面" |
| `overlap.nothing` | in a cell of that table, when that side removed the text | "(removed: nothing is there)" | "（削除されています: 何もありません）" |
| `overlap.row` | the name of a row of that table; `{page}` is the page's title, `{place}` the place in it | "{page}: {place}" | "{page}: {place}" |
| `overlap.place_top` | a place in that table: the information at the top of a page, as a whole | "Information at the top of the page" | "ページ先頭の情報" |
| `overlap.place_key` | a place in that table: one item of the information at the top of a page; `{key}` is its name | "Information at the top of the page: {key}" | "ページ先頭の情報: {key}" |
| `overlap.place_part` | a place in that table: a part of the page that has no number | "A part of the page" | "ページの一部分" |
| `overlap.place_number` | a place in that table: a numbered part of the page | "Part {number}" | "部分 {number}" |
| `overlap.place_named` | a place in that table: a part of the page that has a name; `{id}` is the name | "The part named {id}" | "{id} と名付けられた部分" |
| `overlap.place_page` | a place in that table: the whole page | "The whole page" | "ページ全体" |
| `overlap.place_path` | a place in that table: the page's address | "The page's address" | "ページのアドレス" |
| `quota.open_proposals` | the name of the limit on open proposals, as a clause | "too many open proposals" | "進行中の提案が多すぎます" |
| `quota.revisions` | the name of the limit on revisions of one proposal | "too many revisions of one proposal" | "1 つの提案の修正版が多すぎます" |
| `quota.accepted_bytes` | the name of the limit on text taken into the history in a day | "too much accepted text today" | "本日受け入れられた文章が多すぎます" |
| `quota.hour_person` | the name of the limit on proposals a person opens in an hour | "too many proposals opened in the last hour" | "直近 1 時間に出した提案が多すぎます" |
| `quota.hour_wiki` | the name of the limit on proposals opened in the wiki in an hour | "too many proposals opened in this wiki in the last hour" | "直近 1 時間にこの Wiki で出された提案が多すぎます" |
| `quota.queue` | the name of the limit on acceptances waiting | "too many acceptances waiting" | "待機中の受け入れが多すぎます" |
| `quota.comments_hour_person` | the name of the limit on comments a person makes in an hour | "too many comments in the last hour" | "直近 1 時間のコメントが多すぎます" |
| `quota.counts` | under a refusal by a limit: the limit, the count now and what was asked | "The limit is {allowed}. The count now is {current}, and this asked for {asked}." | "上限は {allowed} です。現在の数は {current} で、今回の要求は {asked} です。" |
| `quota.reset_at` | under a refusal by a limit: when it ends; `{when}` is a time in UTC | "It resets at {when}." | "{when} にリセットされます。" |
| `quota.reset_proposal_closes` | under a refusal by the limit on open proposals | "It resets when one of your open proposals is accepted, declined, withdrawn or superseded." | "あなたの進行中の提案のどれかが、受け入れ・見送り・取り下げ・置き換えのいずれかになるとリセットされます。" |
| `quota.reset_queue` | under a refusal by the limit on acceptances waiting | "It resets when a waiting acceptance gets its turn or gives up." | "待機中の受け入れの順番が来るか、取りやめになるとリセットされます。" |
| `quota.reset_never_revisions` | under a refusal by the limit on revisions | "Waiting does not help: this proposal has all the revisions it can have. Open a new proposal instead." | "待っても解消しません。この提案の修正版は、これ以上増やせません。新しい提案を出してください。" |
| `quota.reset_never_too_big` | under a refusal by a limit that one request can exceed alone | "Waiting does not help: this is more than the limit allows at any time. Make it smaller." | "待っても解消しません。この量は上限を超えています。もっと小さくしてください。" |
| `size.mib` | a size in mebibytes; `{amount}` is the number | "{amount} MiB" | "{amount} MiB" |
| `size.kib` | a size in kibibytes | "{amount} KiB" | "{amount} KiB" |
| `size.bytes` | a size in bytes | "{amount} bytes" | "{amount} バイト" |
| `needs_account.heading` | the heading of the page that tells a visitor who is not signed in that proposing needs an account | "Proposing needs an account" | "提案にはアカウントが必要です" |
| `needs_account.body` | on that page | "You are not signed in, and proposing a change, commenting or reviewing needs an account." | "サインインしていません。変更の提案、コメント、レビューにはアカウントが必要です。" |
| `needs_account.advice` | on that page | "Ask the person who runs this wiki how to get an account." | "アカウントの作り方は、この Wiki を運営している人にお尋ねください。" |
| `refused.not_allowed` | under the heading not allowed, for an act on a proposal | "Your role in this wiki does not include this. Nothing was changed." | "この Wiki でのあなたの役割には、この操作が含まれていません。何も変更していません。" |
| `refused.not_now_heading` | the heading of the page that says an act is not possible now | "Not possible now" | "今はできません" |
| `refused.invalid_heading` | the heading of the page that says what was sent could not be used | "This could not be saved" | "保存できませんでした" |
| `refused.not_in_this_state` | under that heading; `{state}` is the proposal's state | "This proposal is {state}, so this cannot be done now." | "この提案は「{state}」の状態なので、今はこの操作はできません。" |
| `refused.already_decided` | when a reviewer decides twice on one revision | "You have already decided on this revision. A decision is not changed; decide again on the next revision." | "この修正版にはすでに判断を記録しています。判断は変更できません。次の修正版であらためて判断してください。" |
| `refused.own_proposal` | when a proposer tries to approve or ask for changes on their own proposal | "You cannot approve or ask for changes on your own proposal. Ask a reviewer to decide on it; you can still comment." | "自分の提案を承認したり、修正を求めたりすることはできません。ほかのレビュアーに判断を依頼してください。コメントはできます。" |
| `refused.stale_revision` | when a decision is on a revision that is not the latest; `{latest}` is the latest | "This proposal has a newer revision, number {latest}. Read it again and decide on that one." | "この提案には新しい修正版（{latest} 番）があります。読み直して、そちらについて判断してください。" |
| `refused.superseder` | when a proposal that cannot replace another is named; `{state}` is its state | "A proposal that is {state} cannot replace another one." | "「{state}」の提案は、別の提案に代わることはできません。" |
| `refused.changed` | when the proposal changed while a form was being filled in | "The proposal changed while you were working on it. Read it again, then try again." | "作業している間に提案が変更されました。読み直してから、もう一度お試しください。" |
| `invalid.incomplete` | when a form is not the one a page offers | "The form was not complete. Open it again from the page and try again." | "フォームの内容が不完全でした。ページからもう一度開いて、お試しください。" |
| `invalid.path_collides` | when a new page's path or the target of a move collides with a page that stays, or with another new path of the same proposal | "A page whose name differs from this one only in capital letters, or the page you are moving onto, exists already. Choose another title." | "大文字と小文字の違いしかない名前のページ、または移動先のページがすでにあります。別のタイトルにしてください。" |
| `invalid.form_too_large` | when a form is larger than any form can be | "What you sent is larger than a form can carry." | "送信された内容が、フォームで扱える大きさを超えています。" |
| `invalid.summary_missing` | when a proposal is sent without its summary | "Say in a few words what you changed and why." | "何をなぜ変更したのかを、短く書いてください。" |
| `invalid.summary_too_long` | when the summary is too long; `{limit}` is the most characters | "The summary is longer than {limit} characters." | "要約が {limit} 文字を超えています。" |
| `invalid.summary_not_one_line` | when the summary has a line break | "The summary must be one line of plain text." | "要約は、改行を含まない 1 行の文章にしてください。" |
| `invalid.too_many_sources` | when there are too many sources; `{limit}` is the most | "At most {limit} sources can be named." | "出典は {limit} 件までです。" |
| `invalid.bad_source` | when a source is empty, too long or more than one line; `{limit}` is the most bytes | "Each source must be one line, not empty and not longer than {limit} bytes." | "出典は 1 行で、空でなく、{limit} バイト以内にしてください。" |
| `invalid.nothing_proposed` | when a proposal changes nothing | "The text is the same as the page: change it first, then send it." | "文章がページと同じです。先に変更してから送信してください。" |
| `invalid.too_large` | when a proposal is over its size; `{limit}` is the size | "A proposal can hold at most {limit} of text in all." | "1 つの提案で扱える文章は、合計で {limit} までです。" |
| `invalid.page_too_large` | when a page of a proposal is over its size; `{limit}` is the size | "A page can hold at most {limit} of text." | "1 ページで扱える文章は {limit} までです。" |
| `invalid.reason_missing` | when a reason is required and empty | "A reason is needed. Say it kindly and say what could happen next." | "理由が必要です。やさしい言葉で、次にできることも書いてください。" |
| `invalid.reason_too_long` | when a reason is too long; `{limit}` is the size | "The reason is longer than {limit}." | "理由が {limit} を超えています。" |
| `invalid.comment_empty` | when a comment says nothing | "A comment needs some words." | "コメントには文章が必要です。" |
| `invalid.comment_too_long` | when a comment is too long; `{limit}` is the size | "The comment is longer than {limit}." | "コメントが {limit} を超えています。" |
| `invalid.comment_nul` | when a comment on a claim holds the character U+0000 (a bundle could not carry it as it was written) | "A comment cannot hold the character U+0000. Take it out and send the comment again." | "コメントには文字 U+0000 を含められません。取り除いて、もう一度送ってください。" |
| `title.proposals` | the title of the list of proposals | "Proposals · {wiki} · {product}" | "提案 · {wiki} · {product}" |
| `proposals.heading` | its heading | "Proposals" | "提案" |
| `proposals.intro` | under it; `{wiki}` is the wiki's name | "Changes to {wiki} are proposed here, read by others, and taken into the history by someone who is allowed to." | "{wiki} への変更はここで提案され、ほかの人に読まれ、権限のある人によって履歴に取り込まれます。" |
| `proposals.empty` | when the list is empty | "Nobody has proposed anything yet." | "まだ提案はありません。" |
| `proposals.new_page` | the link to the form that proposes a new page | "Propose a new page" | "新しいページを提案する" |
| `proposals.drafts` | the heading of the reader's own drafts | "Your drafts" | "あなたの下書き" |
| `proposals.open` | the heading of the proposals that are not decided | "Open proposals" | "進行中の提案" |
| `proposals.closed` | the heading of the proposals that are decided | "Decided proposals" | "決着済みの提案" |
| `proposals.row_by` | under a proposal in the list; `{when}` is when it last changed | "Proposed by {author} · last changed {when}" | "提案者: {author} · 最終更新 {when}" |
| `proposal.no_summary` | in place of the summary of a draft that has none yet | "(no summary yet)" | "（要約はまだありません）" |
| `proposals.back` | a link back to the list of proposals | "Back to the proposals" | "提案の一覧に戻る" |
| `proposal.back` | a link back to the proposal | "Back to the proposal" | "提案に戻る" |
| `person.unknown` | in place of the name of a person who is not known | "someone" | "ある方" |
| `title.propose_parts` | the title of the page that offers a page's sections and parts; `{page}` is its title | "Choose what to change in {page} · {wiki} · {product}" | "{page} の変更箇所を選ぶ · {wiki} · {product}" |
| `parts.heading` | its heading | "Choose what to change in {page}" | "{page} の変更箇所を選ぶ" |
| `parts.intro` | under it | "You can propose a change to the whole page, to one section, or to one part." | "ページ全体、1 つのセクション、または 1 つの部分への変更を提案できます。" |
| `parts.whole` | the link to the form for the whole page | "The whole page" | "ページ全体" |
| `parts.sections_heading` | the heading of the sections | "Sections" | "セクション" |
| `parts.parts_heading` | the heading of the parts | "Parts" | "部分" |
| `parts.no_sections` | when the page has no headings | "This page has no headings." | "このページには見出しがありません。" |
| `parts.section_label` | the link to the form for one section; `{heading}` is its heading | "Section: {heading}" | "セクション: {heading}" |
| `parts.part_label` | the link to the form for one part; `{excerpt}` is how it begins | "Part {number}: {excerpt}" | "部分 {number}: {excerpt}" |
| `parts.cut` | under a list of parts that is cut; `{limit}` is how many are listed | "Only the first {limit} are listed." | "最初の {limit} 件のみ表示しています。" |
| `parts.back` | a link back to the page; `{page}` is its title | "Back to {page}" | "{page} に戻る" |
| `title.propose_page` | the title of the form that proposes a change to a page | "Propose a change to {page} · {wiki} · {product}" | "{page} への変更を提案する · {wiki} · {product}" |
| `title.propose_new` | the title of the form that proposes a new page | "Propose a new page · {wiki} · {product}" | "新しいページを提案する · {wiki} · {product}" |
| `title.propose_revise` | the title of the form that revises a proposal | "Revise a proposal · {wiki} · {product}" | "提案を修正する · {wiki} · {product}" |
| `propose.heading_page` | the heading of the form that proposes a change to a page | "Propose a change to {page}" | "{page} への変更を提案する" |
| `propose.heading_new` | the heading of the form that proposes a new page | "Propose a new page" | "新しいページを提案する" |
| `propose.heading_revise` | the heading of the form that revises a proposal | "Revise this proposal" | "この提案を修正する" |
| `propose.intro` | under the heading of the form | "Edit the text, say what you changed and why, and send it for review. Nothing changes in the wiki until someone who is allowed to takes your proposal into the history." | "文章を編集し、何をなぜ変更したのかを書いて、レビューに送ってください。権限のある人があなたの提案を履歴に取り込むまで、Wiki は変わりません。" |
| `propose.scope_whole` | on the form: what is being changed | "You are changing the whole page." | "ページ全体を変更します。" |
| `propose.scope_section` | on the form; `{part}` is how the section begins | "You are changing one section: {part}" | "1 つのセクションを変更します: {part}" |
| `propose.scope_part` | on the form; `{part}` is how the part begins | "You are changing one part: {part}" | "1 つの部分を変更します: {part}" |
| `propose.choose` | on the form: the link to the choice of a section or part | "Choose a different section or part" | "別のセクションや部分を選ぶ" |
| `propose.label_text` | the label of the text of a page; `{title}` is its title | "Text of {title}" | "{title} の文章" |
| `propose.label_section` | the label of the text of a section | "Text of this section of {title}" | "{title} のこのセクションの文章" |
| `propose.label_part` | the label of the text of a part | "Text of this part of {title}" | "{title} のこの部分の文章" |
| `propose.label_title` | the label of the title of a new page | "Title of the new page" | "新しいページのタイトル" |
| `propose.title_hint` | under it | "A slash makes a page part of a group, for example Guides/Setup." | "スラッシュを使うと、ページをグループに入れられます。例: Guides/Setup" |
| `propose.new_page_name` | in place of the title of a new page that has none yet | "the new page" | "新しいページ" |
| `propose.label_summary` | the label of the summary; `{limit}` is the most characters | "What and why (up to {limit} characters)" | "何を、なぜ変えるか（{limit} 文字まで）" |
| `propose.summary_hint` | under it | "One line, for example: Correct the date of the first meeting." | "1 行で書いてください。例: 最初の会合の日付を訂正。" |
| `propose.label_sources` | the label of the sources | "Sources (one per line, optional)" | "出典（1 行に 1 件、省略可）" |
| `propose.sources_hint` | under it | "Links or references that support the change." | "変更の裏付けとなるリンクや文献。" |
| `propose.preview` | the button that shows how the text will look | "Preview" | "プレビュー" |
| `propose.show_changes` | the button that shows what the text changes | "Show changes" | "変更点を表示" |
| `propose.save_draft` | the button that keeps the work as a draft | "Save as draft" | "下書きとして保存" |
| `propose.submit` | the button that sends the proposal for review | "Submit" | "送信" |
| `propose.submit_revision` | the button that sends a revision of a proposal for review | "Submit the revision" | "修正を送信" |
| `propose.saved` | after a draft is saved | "Your draft is saved. Only you can see it." | "下書きを保存しました。あなただけが閲覧できます。" |
| `propose.problems` | the heading of what is wrong with a form | "Please fix this first" | "先に次の点を直してください" |
| `propose.continue_draft` | a link to the draft the proposal was kept as | "Continue with your draft" | "下書きの続きを書く" |
| `propose.removed_note` | in place of the text of a page the proposal removes; `{title}` is its title | "This proposal removes {title}." | "この提案は {title} を削除します。" |
| `propose.preview_heading` | the heading of a preview; `{title}` is the page's title | "Preview of {title}" | "{title} のプレビュー" |
| `propose.preview_note` | under it | "This is how your text will look. Nothing is saved yet." | "あなたの文章はこのように表示されます。まだ何も保存されていません。" |
| `propose.suggestions` | the heading of what could be better in a text | "Suggestions" | "改善のヒント" |
| `propose.front_unreadable` | when the information at the top of a page cannot be read | "The information at the top of the page cannot be read. Each line needs a name, a colon and a value." | "ページ先頭の情報が読み取れません。各行は「名前: 値」の形で書いてください。" |
| `propose.front_owned` | when the information at the top of a page changes names only the service writes; `{keys}` names them | "The lines {keys} at the top of the page can only be changed by an administrator of this wiki." | "ページ先頭の {keys} の行は、この Wiki の管理者だけが変更できます。" |
| `propose.title_empty` | when a new page has no title, or a part of it is empty | "A title cannot be empty, and no part of it between slashes can be empty." | "タイトルは空にできません。スラッシュで区切った各部分も空にできません。" |
| `propose.title_reserved` | when a part of a title is a dot or two dots | "A part of a title cannot be a single dot or two dots." | "タイトルの一部をドット 1 つや 2 つだけにすることはできません。" |
| `propose.title_too_long` | when a part of a title is too long | "A part of the title is too long." | "タイトルの一部が長すぎます。" |
| `propose.title_too_deep` | when the whole title is too long or has too many parts | "The title is too long, or has too many parts." | "タイトルが長すぎるか、部分が多すぎます。" |
| `propose.title_taken` | when a new page has the title of a page that exists; `{title}` is it | "A page titled {title} exists already. Propose a change to it instead." | "{title} というタイトルのページはすでにあります。代わりにそのページへの変更を提案してください。" |
| `changes.proposal_heading` | the heading of what a proposal changes | "What it changes" | "変更内容" |
| `changes.proposal_none` | when every page is the page as it is | "The text is the same as the page now: there is nothing to propose." | "文章がいまのページと同じです。提案する変更はありません。" |
| `changes.page_heading` | the heading of one page among the changes; `{title}` is its title | "Page: {title}" | "ページ: {title}" |
| `changes.status_added` | under it: the proposal brings the page | "A new page." | "新しいページです。" |
| `changes.status_removed` | under it: the proposal removes the page | "The page is removed." | "このページは削除されます。" |
| `changes.status_modified` | under it: the proposal changes the page | "The page is changed." | "このページは変更されます。" |
| `changes.info_heading` | the heading of a change to the information at the top of a page | "Information at the top of the page" | "ページ先頭の情報" |
| `changes.part_changed` | the heading of a part that differs; `{number}` is its position | "Part {number} is changed" | "部分 {number} が変更されます" |
| `changes.part_added` | the heading of a part that is new | "Part {number} is added" | "部分 {number} が追加されます" |
| `changes.part_removed` | the heading of a part that is removed | "Part {number} is removed" | "部分 {number} が削除されます" |
| `changes.unchanged_parts` | under a page: how many parts are the same on both sides | "{count} part is the same on both sides." / "{count} parts are the same on both sides." | "変更のない部分が {count} 件あります。" |
| `title.proposal` | the title of a proposal's page; `{summary}` is its summary | "Proposal: {summary} · {wiki} · {product}" | "提案: {summary} · {wiki} · {product}" |
| `proposal.proposed_by` | a fact about a proposal; `{when}` is when it was sent | "Proposed by {author}, {when}." | "提案者: {author}（{when}）" |
| `proposal.pages` | a fact: how many pages it changes | "It changes {count} page." / "It changes {count} pages." | "{count} ページを変更します。" |
| `proposal.revision` | a fact: which revision the page shows | "This is revision {number} of {total}." | "修正版 {number}（全 {total} 件中）です。" |
| `proposal.view` | a fact: the view the proposal is for | "It is for the view {view}." | "ビュー {view} に対する提案です。" |
| `proposal.sources_heading` | the heading of the sources | "Sources" | "出典" |
| `proposal.signed_change` | the link from an accepted proposal to its change in the history | "See the change" | "変更を見る" |
| `proposal.actions_heading` | the heading of what the reader can do | "What you can do" | "できること" |
| `action.continue` | the link that continues a draft | "Continue editing" | "編集を続ける" |
| `action.revise` | the link that revises a proposal | "Revise this proposal" | "この提案を修正する" |
| `action.withdraw` | the link to the form that takes a proposal back | "Withdraw this proposal" | "この提案を取り下げる" |
| `action.ask` | the link to the form that asks for a revision | "Ask for a revision" | "修正を求める" |
| `action.decline` | the link to the form that declines a proposal | "Decline this proposal" | "この提案を見送る" |
| `action.accept` | the button that accepts a proposal | "Accept" | "受け入れる" |
| `thread.heading` | the heading of the discussion on a proposal | "Discussion" | "ディスカッション" |
| `thread.none` | when nobody has commented | "Nobody has commented yet." | "まだコメントはありません。" |
| `comment.meta` | under a comment's author: when, and the revision it was made on | "{when} · on revision {number}" | "{when} · 修正版 {number} について" |
| `comment.on_part` | on a comment about a part that is not among the changes shown | "About part {number} of {title}" | "{title} の部分 {number} について" |
| `comment.orphaned` | on a comment whose part is no longer in the proposal; it was about the text quoted | "Orphaned: the part of {title} this comment was about is no longer in the proposal. It was about this text:" | "孤立したコメント: このコメントの対象だった {title} の部分は、提案から無くなっています。対象だった文章:" |
| `comment.on_this_part` | the link that comments on a part; `{number}` is its position | "Comment on part {number}" | "部分 {number} にコメントする" |
| `comment.reply` | the link that replies to a comment | "Reply to {author}" | "{author} に返信する" |
| `comment_form.label` | the label of the comment text | "Add a comment" | "コメントを書く" |
| `comment_form.button` | the button that sends a comment | "Comment" | "コメントする" |
| `comment_form.about_part` | on the comment form: what the comment is about | "Your comment is about part {number} of {title}." | "このコメントは {title} の部分 {number} についてです。" |
| `comment_form.reply_to` | on the comment form: whom it replies to | "Your comment is a reply to {author}." | "このコメントは {author} への返信です。" |
| `decisions.heading` | the heading of the reviewers' decisions | "Decisions" | "判断" |
| `decisions.none` | when no reviewer has decided | "No reviewer has decided yet." | "まだ判断したレビュアーはいません。" |
| `decision.approved` | a decision: approved; `{number}` is the revision it is on | "{reviewer} approved, on revision {number}." | "{reviewer} が承認しました（修正版 {number} について）。" |
| `decision.requested` | a decision: changes requested | "{reviewer} asked for changes, on revision {number}." | "{reviewer} が修正を求めました（修正版 {number} について）。" |
| `decision.older` | under a decision on an earlier revision | "A newer revision was written after this. The decision no longer counts toward accepting it." | "この後に新しい修正版が書かれました。この判断は、受け入れの条件としてはもう数えられません。" |
| `decide.label` | the label of the note with a decision | "A note with your decision (optional)" | "判断に添えるメモ（省略可）" |
| `decide.approve` | the button that approves the revision | "Approve this revision" | "この修正版を承認する" |
| `decide.request` | the button that asks for changes | "Request changes" | "修正を求める" |
| `title.decline` | the title of the form that declines a proposal | "Decline a proposal · {wiki} · {product}" | "提案を見送る · {wiki} · {product}" |
| `title.withdraw` | the title of the form that takes a proposal back | "Withdraw a proposal · {wiki} · {product}" | "提案を取り下げる · {wiki} · {product}" |
| `title.ask` | the title of the form that asks for a revision | "Ask for a revision · {wiki} · {product}" | "修正を求める · {wiki} · {product}" |
| `reason.decline_heading` | the heading of the form that declines a proposal | "Decline this proposal" | "この提案を見送る" |
| `reason.decline_intro` | under it | "Thank the proposer for the effort, say why the proposal is not taken into the history, and say what could be done next. The proposer is told, and everyone who reads the proposal sees your reason." | "提案者にお礼を述べたうえで、履歴に取り込まない理由と、次にできることを書いてください。提案者に伝わり、提案を読む人全員に理由が表示されます。" |
| `reason.decline_button` | the button that declines | "Decline" | "見送る" |
| `reason.withdraw_heading` | the heading of the form that takes a proposal back | "Withdraw this proposal" | "この提案を取り下げる" |
| `reason.withdraw_intro` | under it | "Say why you are taking the proposal back. It stays here for the record, and everyone who reads it sees your reason." | "提案を取り下げる理由を書いてください。提案は記録として残り、読む人全員に理由が表示されます。" |
| `reason.withdraw_button` | the button that withdraws | "Withdraw" | "取り下げる" |
| `reason.ask_heading` | the heading of the form that asks for a revision | "Ask for a revision" | "修正を求める" |
| `reason.ask_intro` | under it | "Say what needs to change, and why, so that the proposer knows what to do. The proposer is told and can send a new revision." | "何をなぜ直す必要があるのかを書いて、提案者が次に何をすればよいか分かるようにしてください。提案者に伝わり、新しい修正版を送れます。" |
| `reason.ask_button` | the button that asks for a revision | "Ask for a revision" | "修正を求める" |
| `reason.label` | the label of the reason | "Reason" | "理由" |
| `title.discussion` | the title of the discussion of a page | "Discussion of {page} · {wiki} · {product}" | "{page} のディスカッション · {wiki} · {product}" |
| `discussion.heading` | its heading | "Discussion of {page}" | "{page} のディスカッション" |
| `discussion.intro` | under it | "What has been said about this page so far: the proposals that change it, each with its discussion." | "このページについてこれまでに語られたこと。ページを変更する提案と、それぞれのディスカッションです。" |
| `discussion.empty` | when no proposal touches the page | "No proposal changes this page yet." | "このページを変更する提案はまだありません。" |
| `discussion.cut` | when the proposals looked through are cut; `{limit}` is how many | "Only the newest {limit} proposals were looked through." | "新しい {limit} 件の提案のみ確認しました。" |
| `discussion.page` | the link to the page; `{page}` is its title | "Read {page}" | "{page} を読む" |
| `discussion.propose` | the link to the form that proposes a change to the page | "Propose a change to this page" | "このページへの変更を提案する" |
| `lint.bom` | a suggestion for a text, from the linter's finding `MKUP-19-bom`; `{guideline}` is the guideline it comes from | "{guideline}: The text starts with a byte-order mark." | "{guideline}: テキストの先頭にバイトオーダーマークがあります。" |
| `lint.crlf` | a suggestion for a text, from the linter's finding `MKUP-19-crlf`; `{guideline}` is the guideline it comes from | "{guideline}: The page uses CR LF line endings; LF is recommended." | "{guideline}: このページの改行は CR LF です。LF をおすすめします。" |
| `lint.newline` | a suggestion for a text, from the linter's finding `MKUP-19-newline`; `{guideline}` is the guideline it comes from | "{guideline}: The text does not end with a line break." | "{guideline}: テキストの末尾に改行がありません。" |
| `lint.tabs` | a suggestion for a text, from the linter's finding `MKUP-19-tabs`; `{guideline}` is the guideline it comes from | "{guideline}: A tab character is used outside code; spaces are recommended." | "{guideline}: コード以外でタブ文字が使われています。空白をおすすめします。" |
| `lint.no_info` | a suggestion for a text, from the linter's finding `META-1-missing`; `{guideline}` is the guideline it comes from | "{guideline}: The page has no information at the top. A title there makes the page portable." | "{guideline}: ページ先頭に情報がありません。タイトルを書いておくと、ページをほかの場所へ移しやすくなります。" |
| `lint.no_title` | a suggestion for a text, from the linter's finding `META-2-title`; `{guideline}` is the guideline it comes from | "{guideline}: The information at the top of the page has no title." | "{guideline}: ページ先頭の情報にタイトルがありません。" |
| `lint.coerced` | a suggestion for a text, from the linter's finding `META-3-coerced`; `{guideline}` is the guideline it comes from | "{guideline}: A value at the top of the page was read as another kind of value than you may mean." | "{guideline}: ページ先頭の値が、意図と異なる種類の値として読まれました。" |
| `lint.list` | a suggestion for a text, from the linter's finding `META-4-list`; `{guideline}` is the guideline it comes from | "{guideline}: A value at the top of the page that should be a list of texts is not one." | "{guideline}: ページ先頭の値のうち、文字列の一覧であるべきものが一覧になっていません。" |
| `lint.status` | a suggestion for a text, from the linter's finding `META-6-status`; `{guideline}` is the guideline it comes from | "{guideline}: The status at the top of the page is not one of the recommended ones." | "{guideline}: ページ先頭の状態が、推奨されている値ではありません。" |
| `lint.redirect` | a suggestion for a text, from the linter's finding `META-7-redirect`; `{guideline}` is the guideline it comes from | "{guideline}: The page is a redirect but names no page to redirect to." | "{guideline}: このページはリダイレクトですが、移動先のページが書かれていません。" |
| `lint.visibility` | a suggestion for a text, from the linter's finding `META-13-visibility`; `{guideline}` is the guideline it comes from | "{guideline}: The visibility at the top of the page is not public, internal or restricted." | "{guideline}: ページ先頭の公開範囲（visibility）が、public・internal・restricted のどれでもありません。" |
| `lint.secret` | a suggestion for a text, from the linter's finding `META-14-secret`; `{guideline}` is the guideline it comes from | "{guideline}: A name at the top of the page looks like a secret. A page is not the place for secrets." | "{guideline}: ページ先頭に、秘密情報のように見える名前があります。ページは秘密を書く場所ではありません。" |
| `lint.duplicate_id` | a suggestion for a text, from the linter's finding `MKUP-9-duplicate`; `{guideline}` is the guideline it comes from | "{guideline}: Two parts of the page have the same identifier." | "{guideline}: ページ内の 2 つの部分が同じ識別子を持っています。" |
| `lint.unclosed` | a suggestion for a text, from the linter's finding `EXT-4-unclosed`; `{guideline}` is the guideline it comes from | "{guideline}: A container is opened and never closed." | "{guideline}: 開いたコンテナが閉じられていません。" |
| `lint.callout` | a suggestion for a text, from the linter's finding `MKUP-15-callout`; `{guideline}` is the guideline it comes from | "{guideline}: A callout is not one of the usual kinds." | "{guideline}: 注意書きの種類が、よく使われるものではありません。" |
| `lint.container` | a suggestion for a text, from the linter's finding `MKUP-15-container`; `{guideline}` is the guideline it comes from | "{guideline}: A container has a name this wiki does not know." | "{guideline}: この Wiki が知らない名前のコンテナがあります。" |
| `lint.heading_top` | a suggestion for a text, from the linter's finding `MKUP-8-h1`; `{guideline}` is the guideline it comes from | "{guideline}: The page uses a top-level heading, or skips a heading level." | "{guideline}: ページが最上位の見出しを使っているか、見出しのレベルを飛ばしています。" |
| `lint.heading_dup` | a suggestion for a text, from the linter's finding `MKUP-8-duplicate-heading`; `{guideline}` is the guideline it comes from | "{guideline}: Two headings have the same text, so their links share a name." | "{guideline}: 同じ文面の見出しが 2 つあり、リンク先の名前が重なります。" |
| `lint.tags` | a suggestion for a text, from the linter's finding `MKUP-14-tags`; `{guideline}` is the guideline it comes from | "{guideline}: A tag is not written the usual way." | "{guideline}: タグの書き方が一般的な形ではありません。" |
| `lint.empty_label` | a suggestion for a text, from the linter's finding `MKUP-4-empty-label`; `{guideline}` is the guideline it comes from | "{guideline}: A link has an empty label." | "{guideline}: ラベルが空のリンクがあります。" |
| `lint.empty_target` | a suggestion for a text, from the linter's finding `MKUP-4-empty`; `{guideline}` is the guideline it comes from | "{guideline}: A link has no target." | "{guideline}: 行き先のないリンクがあります。" |
| `lint.missing_part_ref` | a suggestion for a text, from the linter's finding `MKUP-9-missing-block`; `{guideline}` is the guideline it comes from | "{guideline}: A link to a part of this page points to a part that does not exist." | "{guideline}: このページ内の部分へのリンクが、存在しない部分を指しています。" |
| `lint.prefix` | a suggestion for a text, from the linter's finding `MKUP-13-prefix`; `{guideline}` is the guideline it comes from | "{guideline}: A link names a place with a prefix the wiki does not use." | "{guideline}: リンクが、この Wiki で使われない接頭辞で場所を指しています。" |
| `lint.order` | a suggestion for a text, from the linter's finding `MKUP-6-order`; `{guideline}` is the guideline it comes from | "{guideline}: A link could mean more than one page; the nearest one is taken." | "{guideline}: リンクが複数のページを指しうるため、いちばん近いページが選ばれます。" |
| `lint.dangling` | a suggestion for a text, from the linter's finding `NAV-3-dangling`; `{guideline}` is the guideline it comes from | "{guideline}: A link leads to a page that does not exist yet." | "{guideline}: まだ存在しないページへのリンクがあります。" |
| `lint.ambiguous` | a suggestion for a text, from the linter's finding `MKUP-5-ambiguous`; `{guideline}` is the guideline it comes from | "{guideline}: A link matches several pages and none is nearer." | "{guideline}: リンクが複数のページに当てはまり、どれがいちばん近いかを決められません。" |
| `lint.other` | a suggestion for a text, from the linter's finding `any other code`; `{guideline}` is the guideline it comes from | "{guideline}: The linter has a suggestion for this text." | "{guideline}: このテキストについて、改善のヒントがあります。" |
| `header.account_nav` | the label of the account strip in the banner (for a screen reader) | "Account" | "アカウント" |
| `header.signed_in` | the banner, a link to the account page; `{name}` is the signed-in person's name | "Signed in as {name}" | "{name} としてサインイン中" |
| `header.sign_out` | the banner and the sign-out page, the button that signs the browser out | "Sign out" | "サインアウト" |
| `header.sign_in` | the banner of a signed-out visitor, a link to the sign-in page; shown only where sign-in is served | "Sign in" | "サインイン" |
| `title.form_expired` | the title of the page that says a form did not match the sign-in it was sent from | "Form expired · {product}" | "フォームの有効期限が切れました · {product}" |
| `form_expired.heading` | its heading | "The form has expired" | "フォームの有効期限が切れました" |
| `form_expired.body` | its sentence | "This form could not be matched to your sign-in, so nothing was changed. It may be old, or you may have signed in or out since you opened it. Go back, reload the page and try again." | "このフォームをあなたのサインインと照合できなかったため、何も変更していません。フォームが古いか、開いたあとにサインインまたはサインアウトした可能性があります。前のページに戻り、再読み込みしてからもう一度お試しください。" |
| `title.web_only` | the title of the page that says an act is done at the site by a person who is signed in, shown to a request that presents an API token | "Done at the site only · {product}" | "サイト上でのみ行えます · {product}" |
| `web_only.heading` | its heading | "This is done at the site, not with a token" | "この操作はサイト上で行うもので、トークンでは行えません" |
| `web_only.body` | its sentence; the acts are moderation, restrictions, protections, grants and the decision of an appeal | "This can only be done by a person who is signed in, on the site's own page. An API token cannot do it, so nothing was changed." | "この操作は、サインインした人が、サイトのページから行うものです。API トークンでは行えないため、何も変更していません。" |
| `problem.unavailable` | under a form of the sign-in pages when the server could not do what was asked; nothing was changed | "That did not work this time, and nothing was changed. Try again in a while; if it keeps happening, tell the person who runs this server." | "今回は処理できず、何も変更していません。しばらくしてからもう一度お試しください。何度も起きる場合は、このサーバーの管理者にお知らせください。" |
| `title.sign_in` | the title of the sign-in page | "Sign in · {product}" | "サインイン · {product}" |
| `sign_in.heading` | the heading of the sign-in page | "Sign in" | "サインイン" |
| `sign_in.login_label` | the label of the sign-in name field, on the sign-in page and the pages that make an account | "Sign-in name" | "サインイン名" |
| `sign_in.password_label` | the label of the password field of the sign-in page | "Password" | "パスワード" |
| `sign_in.button` | the button of the sign-in page | "Sign in" | "サインインする" |
| `sign_in.failed` | on the sign-in page after a sign-in that did not work; it never says whether the name exists | "That sign-in name and password did not match. Check both and try again." | "サインイン名とパスワードが一致しませんでした。両方を確かめて、もう一度お試しください。" |
| `sign_in.locked` | on the sign-in page when there have been too many attempts from this name or this address | "There have been too many attempts. Wait a while before trying again." | "試行回数が多すぎます。しばらく待ってからもう一度お試しください。" |
| `sign_in.busy` | on the sign-in page when the server is checking as many passwords as it allows | "The server is busy right now. Try again in a moment." | "サーバーがただいま混み合っています。少し待ってからもう一度お試しください。" |
| `sign_in.already` | on the sign-in page of someone who is signed in; `{name}` is their name | "You are signed in as {name}." | "{name} としてサインインしています。" |
| `sign_in.to_account` | a link on that page to the account page | "Go to your account" | "アカウントへ移動" |
| `sign_in.invitation_only` | under the sign-in form when accounts come only from invitations | "Ask the person who runs this wiki for an invitation." | "招待が必要な場合は、この Wiki を運営している人にお願いしてください。" |
| `sign_in.join` | under the sign-in form, a link to the page that makes an account; shown only where anyone may join | "Join this wiki" | "この Wiki に参加する" |
| `title.sign_out` | the title of the sign-out page | "Sign out · {product}" | "サインアウト · {product}" |
| `sign_out.heading` | the heading of the sign-out page | "Sign out" | "サインアウト" |
| `sign_out.body` | its sentence, above the button | "This signs this browser out. Other browsers that are signed in to your account stay signed in." | "このブラウザーをサインアウトします。ほかのブラウザーでのサインインはそのまま続きます。" |
| `sign_out.not_signed_in` | on the sign-out page of a visitor who is not signed in | "You are not signed in." | "サインインしていません。" |
| `title.join` | the title of the page where anyone may make an account | "Join · {product}" | "参加 · {product}" |
| `join.heading` | its heading | "Join this wiki" | "この Wiki に参加する" |
| `join.intro` | under that heading | "Choose a sign-in name and a password to make your account. Nobody, including the person who runs this server, can read your password." | "サインイン名とパスワードを決めて、アカウントを作ります。パスワードは、このサーバーの管理者を含め、誰にも読まれません。" |
| `join.button` | the button of that page | "Join" | "参加する" |
| `join_closed.heading` | the heading of the page shown where joining is not open | "Joining is not open" | "参加は受け付けていません" |
| `join_closed.body` | its sentence | "Accounts here are made from invitations. Ask the person who runs this wiki for an invitation." | "ここでのアカウントは、招待から作られます。この Wiki を運営している人に招待をお願いしてください。" |
| `title.invite` | the title of the page an invitation link opens | "Invitation · {product}" | "招待 · {product}" |
| `invite.heading` | its heading | "You are invited" | "招待されています" |
| `invite.intro` | under that heading | "Choose a sign-in name and a password to make your account. This link works once. Nobody, including the person who runs this server, can read your password." | "サインイン名とパスワードを決めて、アカウントを作ります。このリンクは 1 回だけ使えます。パスワードは、このサーバーの管理者を含め、誰にも読まれません。" |
| `invite.button` | the button of that page | "Make my account" | "アカウントを作る" |
| `invite_unusable.heading` | the heading of the page an invitation link opens when it cannot be used | "This invitation cannot be used" | "この招待は使えません" |
| `invite_unusable.body` | its sentence; the same for a link that was used, one that ended and one that never existed | "It may have been used already, or it may have ended. Ask the person who runs this wiki for a new one." | "すでに使われたか、期限が切れた可能性があります。新しい招待を、この Wiki を運営している人にお願いしてください。" |
| `account_form.name_label` | the label of the name field of the pages that make an account | "Your name" | "あなたの名前" |
| `account_form.name_hint` | under that field | "The name other people see next to what you write. Any script is fine." | "あなたが書いたものの横に、ほかの人へ表示される名前です。どの文字でも使えます。" |
| `account_form.login_hint` | under the sign-in name field of the pages that make an account | "3 to 64 characters: letters a to z, digits, dots, underscores and hyphens. Capital letters count as small ones." | "3 から 64 文字で、英字 a から z、数字、ドット、アンダースコア、ハイフンが使えます。大文字は小文字として扱われます。" |
| `account_form.password_label` | the label of the password field of the pages that make an account | "Choose a password" | "パスワードを決める" |
| `account_form.password_hint` | under that field; `{min}` is the fewest characters | "At least {min} characters. There are no other rules; a long sentence makes a good password." | "{min} 文字以上です。ほかの決まりはありません。長い文章は、よいパスワードになります。" |
| `account_form.login_taken` | a problem: the sign-in name belongs to another account | "That sign-in name is taken. Choose another one." | "そのサインイン名は使われています。別の名前を選んでください。" |
| `account_form.login_length` | a problem: the sign-in name is too short or too long | "A sign-in name has 3 to 64 characters." | "サインイン名は 3 から 64 文字です。" |
| `account_form.login_characters` | a problem: the sign-in name has a character it may not | "A sign-in name uses letters a to z, digits, dots, underscores and hyphens, and starts with a letter or a digit." | "サインイン名には、英字 a から z、数字、ドット、アンダースコア、ハイフンだけを使い、先頭は英字か数字にします。" |
| `account_form.login_id_shape` | a problem: the sign-in name is written like an account id | "A sign-in name cannot be written like an account id (eight, four, four, four and twelve characters, a to f or digits, joined by hyphens). Choose another one." | "サインイン名を、アカウント ID と同じ書き方（a から f の英字と数字を、ハイフンで区切って 8・4・4・4・12 文字に並べた形）にすることはできません。別の名前を選んでください。" |
| `account_form.name_length` | a problem: the name is empty or too long | "A name has 1 to 120 characters." | "名前は 1 から 120 文字です。" |
| `account_form.name_control` | a problem: the name has a line break or a control character | "A name cannot contain line breaks or control characters." | "名前に改行や制御文字は使えません。" |
| `account_form.name_space` | a problem: the name starts or ends with a space | "A name cannot start or end with a space." | "名前の先頭と末尾に空白は使えません。" |
| `account_form.name_reserved` | a problem: the name has the form a deleted account is shown in | "A former member is shown in this form, so it cannot be a name. Choose another." | "これは元メンバーを示すときの形なので、名前にはできません。別の名前にしてください。" |
| `account_form.password_short` | a problem: the password is too short; `{min}` is the fewest characters | "A password needs at least {min} characters." | "パスワードは {min} 文字以上にしてください。" |
| `account_form.password_long` | a problem: the password is too long | "That password is too long." | "そのパスワードは長すぎます。" |
| `title.account` | the title of the account page | "Your account · {product}" | "あなたのアカウント · {product}" |
| `account.heading` | the heading of the account page | "Your account" | "あなたのアカウント" |
| `account.name_heading` | the heading of its first section | "Your name" | "あなたの名前" |
| `account.name_label` | the label of the field in that section | "Name" | "名前" |
| `account.name_hint` | under that field | "The name other people see next to what you write." | "あなたが書いたものの横に、ほかの人へ表示される名前です。" |
| `account.name_button` | the button of that section | "Save name" | "名前を保存" |
| `account.name_saved` | a note at the top of the page after the name was saved | "Your name was saved." | "名前を保存しました。" |
| `account.sessions_heading` | the heading of the section that lists where the account is signed in | "Where you are signed in" | "サインインしている場所" |
| `account.sessions_intro` | under that heading | "Each line is a browser that is signed in to your account now. Ending a session signs that browser out." | "各行は、いまあなたのアカウントにサインインしているブラウザーです。セッションを終了すると、そのブラウザーはサインアウトされます。" |
| `account.session_line` | one line of that list; `{started}` and `{ends}` are moments | "Started {started}; ends {ends}" | "開始 {started}、終了予定 {ends}" |
| `account.session_current` | beside the line of the browser being used | "This is the browser you are using." | "いま使っているブラウザーです。" |
| `account.session_end` | the button on each line of that list | "End this session" | "このセッションを終了" |
| `account.session_ended` | a note at the top of the page after a session was ended | "That session was ended." | "そのセッションを終了しました。" |
| `account.tokens_heading` | the heading of the section on API tokens | "API tokens" | "API トークン" |
| `account.tokens_intro` | under that heading | "An API token lets a program act as you through the write API. It can do no more than the scope you give it, and no more than your roles allow. It is shown once, when you make it." | "API トークンを使うと、プログラムがあなたとして書き込み API を使えます。トークンにできるのは、与えたスコープの範囲と、あなたの役割で許される範囲までです。作成したときに 1 回だけ表示されます。" |
| `account.tokens_none` | instead of the list when the account has no tokens | "You have no tokens." | "トークンはありません。" |
| `account.token_unlabelled` | the name of a token that was given no note | "A token with no note" | "メモのないトークン" |
| `account.token_scope` | one line of the list of tokens; `{scope}` is one of the five scopes | "Scope: {scope}" | "スコープ: {scope}" |
| `account.token_live` | one line of the list of tokens; `{when}` is a moment | "Works until {when}" | "{when} まで使えます" |
| `account.token_expired` | the same for a token that has ended | "Ended {when}" | "{when} に期限が切れました" |
| `account.token_revoked` | the same for a token its owner revoked | "Revoked {when}" | "{when} に取り消されました" |
| `account.token_revoke` | the button on each live token | "Revoke" | "取り消す" |
| `account.token_revoked_note` | a note at the top of the page after a token was revoked | "That token was revoked." | "そのトークンを取り消しました。" |
| `account.token_new_heading` | the heading of the form that makes a token | "Make a token" | "トークンを作る" |
| `account.token_label` | the label of the note field of that form | "What is it for?" | "用途" |
| `account.token_label_hint` | under that field | "A short note to recognise it by, up to 80 characters." | "見分けるための短いメモです。80 文字までです。" |
| `account.token_scope_label` | the label of the scope field of that form | "Scope" | "スコープ" |
| `account.scope_read` | an option of that field and the name of the scope on the list | "Read: pages, history and proposals" | "読み取り: ページ、履歴、提案" |
| `account.scope_propose` | an option of that field | "Propose: also comment and propose changes" | "提案: コメントと変更の提案も可能" |
| `account.scope_review` | an option of that field | "Review: also review proposals" | "レビュー: 提案のレビューも可能" |
| `account.scope_accept` | an option of that field | "Accept: also accept proposals" | "受け入れ: 提案の受け入れも可能" |
| `account.scope_admin` | an option of that field | "Admin: everything your roles allow" | "管理: あなたの役割で許されるすべて" |
| `account.token_lifetime_label` | the label of the lifetime field of that form | "Works for" | "有効期間" |
| `account.lifetime_day` | an option of that field | "1 day" | "1 日" |
| `account.lifetime_week` | an option of that field | "7 days" | "7 日" |
| `account.lifetime_month` | an option of that field | "30 days" | "30 日" |
| `account.lifetime_quarter` | an option of that field | "90 days" | "90 日" |
| `account.lifetime_year` | an option of that field | "1 year" | "1 年" |
| `account.token_button` | the button of that form | "Make token" | "トークンを作る" |
| `account.token_made_heading` | the heading of the box that shows a token once, at the top of the page | "Your new token" | "新しいトークン" |
| `account.token_made_body` | in that box | "Copy it now. It is shown only this once and cannot be shown again." | "いまコピーしてください。表示されるのは今回 1 回だけで、あとから再表示することはできません。" |
| `account.token_made_use` | in that box | "A program sends it in the Authorization header, as Bearer followed by the token." | "プログラムは、Authorization ヘッダーに Bearer とトークンを続けて送ります。" |
| `account.token_too_many` | a problem: the account holds as many live tokens as it may; `{max}` is the most | "You already have {max} live tokens. Revoke one first." | "有効なトークンがすでに {max} 個あります。先に 1 つ取り消してください。" |
| `account.token_label_long` | a problem: the note is too long | "The note is too long: at most 80 characters." | "メモが長すぎます。80 文字までです。" |
| `sign_in.provider` | the link on the sign-in page that signs in through the provider; `{provider}` is the provider's host name | "Sign in with {provider}" | "{provider} でサインイン" |
| `sign_in.provider_joins` | under that link, where the server lets a first sign-in through the provider make an account | "The first time you sign in with {provider}, an account is made for you." | "{provider} で初めてサインインすると、アカウントが作られます。" |
| `sign_in.provider_failed` | a problem on the sign-in page after a sign-in through the provider did not work (the reason is for the operator's log) | "The sign-in with {provider} did not work, and nothing was changed. Try again; if it keeps happening, tell the person who runs this server." | "{provider} でのサインインがうまくいきませんでした。何も変更していません。もう一度お試しください。繰り返し起きる場合は、このサーバーの管理者にお知らせください。" |
| `sign_in.provider_state` | a problem: the provider sent the browser back with a sign-in that this browser did not start, that was used already, or that took too long | "This sign-in did not start in this browser, or it has been used already, or it took too long. Start it again from this page." | "このサインインは、このブラウザーで始めたものではないか、すでに使われたか、時間がかかりすぎました。このページからもう一度始めてください。" |
| `sign_in.provider_not_linked` | a problem: the provider vouched for the person, no account is linked to that sign-in and the server does not let a first sign-in make one | "The provider knows you, but no account here is linked to your sign-in there. Ask the person who runs this wiki for an invitation." | "プロバイダーはあなたを確認しましたが、そのサインインに結び付いたアカウントがここにはありません。招待が必要です。この Wiki を運営している人にお願いしてください。" |
| `sign_in.provider_unreachable` | a problem: the server could not reach the provider | "The provider could not be reached right now, and nothing was changed. Try again in a while." | "いまプロバイダーに接続できません。何も変更していません。しばらくしてからもう一度お試しください。" |
| `invite.provider_intro` | on an invitation page, above the link that uses the provider instead of a password | "Or, instead of a password, let your provider vouch for you. Your account is then tied to that sign-in, and there is no password to remember." | "パスワードの代わりに、プロバイダーに本人確認を任せることもできます。その場合、アカウントはそのサインインに結び付き、パスワードを覚える必要はありません。" |
| `invite.provider_link` | the link on an invitation page that makes the account through the provider | "Use {provider} instead of a password" | "パスワードの代わりに {provider} を使う" |
| `invite.provider_taken` | a problem on the sign-in page: the person's sign-in through the provider has an account already, so the invitation was not used | "Your sign-in with {provider} already has an account here, so this invitation was not used. Sign in with {provider} instead." | "{provider} でのサインインにはすでにここのアカウントがあるため、この招待は使われていません。代わりに {provider} でサインインしてください。" |
| `title.landing` | the title of the page that moves the browser on after a sign-in through the provider | "Signing in · {product}" | "サインインしています · {product}" |
| `landing.body` | on that page; `{link}` is the next message | "Signing you in. If this page does not move on by itself, {link}." | "サインインしています。このページが自動で切り替わらない場合は、{link}。" |
| `landing.continue` | the link in that sentence, to the page the person asked for | "continue to the page you asked for" | "開こうとしていたページへ進んでください" |
| `sign_in.provider_not_navigation` | a problem: the address that starts a sign-in with the provider was reached by something other than the person opening it themselves (an image or a script on another page) | "A sign-in with a provider starts only when you open its address yourself, from this site's sign-in page. Nothing was started. Use the button on this page." | "プロバイダーでのサインインは、このサイトのサインインのページから、ご自身でアドレスを開いたときにだけ始まります。何も開始されていません。このページのボタンをお使いください。" |
| `account.token_password_label` | the label of the password field of the form that makes a token | "Your password" | "パスワード" |
| `account.token_password_hint` | under that field: why the password is asked again | "Asked again because a token keeps working after you sign out." | "トークンはサインアウトした後も使えるため、パスワードをもう一度確認します。" |
| `account.token_password_wrong` | a problem: the password given to make a token was not right | "The password was not right, so no token was made." | "パスワードが違うため、トークンは作られませんでした。" |
| `account.token_provider_hint` | in the form that makes a token, for an account that signs in through a provider and so has no password | "This account signs in through a provider and has no password. A token can be made only within ten minutes of signing in." | "このアカウントはプロバイダーでサインインし、パスワードはありません。トークンは、サインインしてから 10 分以内にだけ作れます。" |
| `account.token_sign_in_again` | a problem: the account has no password and its sign-in is older than ten minutes | "Your last sign-in was too long ago, so no token was made. Sign out, sign in again, and make the token within ten minutes." | "最後のサインインから時間がたっているため、トークンは作られませんでした。サインアウトしてもう一度サインインし、10 分以内にトークンを作ってください。" |
| `account.password_heading` | the heading of the section of the account page that changes the password | "Password" | "パスワード" |
| `account.password_intro` | under that heading, for an account that has a password | "Changing your password ends every other session of this account and every API token it has. This browser stays signed in." | "パスワードを変更すると、このアカウントのほかのセッションとすべての API トークンが終了します。このブラウザーはサインインしたままです。" |
| `account.password_none` | under that heading, for an account that signs in through a provider and has no password | "This account has no password: it signs in through a provider." | "このアカウントにはパスワードがありません。プロバイダーでサインインします。" |
| `account.password_current_label` | the label of the field for the password now in use | "Current password" | "現在のパスワード" |
| `account.password_new_label` | the label of the field for the new password | "New password" | "新しいパスワード" |
| `account.password_button` | the button that changes the password | "Change password" | "パスワードを変更" |
| `account.password_wrong` | a problem: the current password given was not right | "The current password was not right. Nothing was changed." | "現在のパスワードが違います。何も変更していません。" |
| `account.password_changed` | a note at the top of the account page after the password was changed | "Your password was changed. Every other session and every API token of this account has ended." | "パスワードを変更しました。このアカウントのほかのセッションとすべての API トークンは終了しました。" |
| `page.link_why` | a page's tools: the link to the page that shows where each paragraph came from | "Why is this here?" | "なぜここにあるのか" |
| `claim.link` | at the end of a paragraph that holds a claim: the link to that claim's page | "Sources and views" | "出典とビュー" |
| `claim.link_name` | the accessible name of that link; `{paragraph}` says which paragraph | "Sources and views: {paragraph}" | "出典とビュー: {paragraph}" |
| `claim.link_name_nth` | the accessible name of that link where a paragraph holds several claims; `{n}` of `{total}` | "Sources and views, claim {n} of {total}: {paragraph}" | "出典とビュー（主張 {n}/{total}）: {paragraph}" |
| `claim.paragraph_start` | in that name: the paragraph, by its first words (`{text}`) | "paragraph beginning “{text}”" | "「{text}」で始まる段落" |
| `claim.paragraph_empty` | in that name: a paragraph with no words to quote | "paragraph without text" | "文字のない段落" |
| `title.claim` | the title of a claim's page; `{wiki}` is the wiki's name | "Sources and views · {wiki} · {product}" | "出典とビュー · {wiki} · {product}" |
| `claim.heading` | the heading of a claim's page | "Sources and views" | "出典とビュー" |
| `claim.kind` | the first line of a claim's page; `{kind}` is one of the kinds below | "What kind of statement it is: {kind}." | "この主張の種類: {kind}。" |
| `claim.kind_observation` | a kind of statement | "an observation" | "観察" |
| `claim.kind_interpretation` | a kind of statement | "an interpretation" | "解釈" |
| `claim.kind_hypothesis` | a kind of statement | "a hypothesis" | "仮説" |
| `claim.kind_opinion` | a kind of statement | "an opinion" | "意見" |
| `claim.kind_decision` | a kind of statement | "a decision" | "決定" |
| `claim.kind_policy` | a kind of statement | "a policy" | "方針" |
| `claim.kind_question` | a kind of statement | "a question" | "問い" |
| `claim.kind_unknown` | a kind of statement: none was said | "not said" | "未記入" |
| `claim.said_heading` | the heading of the list of pages that say the claim | "Where it is said" | "この主張が述べられている場所" |
| `claim.said_nowhere` | in place of that list when no page has the paragraph now | "No page has the paragraph this claim is said in, as the pages are now." | "この主張が述べられている段落は、現在のどのページにもありません。" |
| `claim.sources_heading` | the heading of a claim's sources | "Sources" | "出典" |
| `claim.sources_none` | under it when the claim has none | "No source is attached to this claim." | "この主張に付けられた出典はありません。" |
| `claim.source_line` | one source of a claim; `{id}` is its identifier, `{kind}` one of the kinds below, `{how}` one of the phrases below | "Source {id} ({kind}): {how}." | "出典 {id}（{kind}）: {how}。" |
| `claim.source_primary` | a kind of source | "primary" | "一次資料" |
| `claim.source_secondary` | a kind of source | "secondary" | "二次資料" |
| `claim.source_observational` | a kind of source | "observational" | "観察の記録" |
| `claim.source_computational` | a kind of source | "computational" | "計算の結果" |
| `claim.source_anecdotal` | a kind of source | "anecdotal" | "本人の話" |
| `claim.source_other` | a kind of source | "another kind" | "その他" |
| `claim.source_unreadable` | in place of the kind of a source whose file the wiki cannot read | "its file cannot be read" | "ファイルを読み取れません" |
| `claim.source_line_named` | one source of a claim whose file the wiki can read; `{name}` is made of the messages below, `{kind}` is one of the kinds above, `{how}` one of the phrases below | "{name} ({kind}): {how}." | "{name}（{kind}）: {how}。" |
| `claim.source_titled` | the first part of a source's name: its title, as written | "“{title}”" | "「{title}」" |
| `claim.source_untitled` | in place of it when the source gives no title | "A source without a title" | "タイトルのない出典" |
| `claim.source_by` | a part of a source's name: its author or publisher, as written | "by {author}" | "{author} による" |
| `claim.source_dated` | a part of a source's name: its date, as written (a year, a season, a day) | "dated {date}" | "日付 {date}" |
| `claim.source_join` | joins two parts of a source's name | "{first}, {second}" | "{first}、{second}" |
| `claim.source_found_at` | after a source's line, when it gives a reference: the reference as written, never made a link | "Where it is found: {reference}." | "所在: {reference}。" |
| `claim.source_identifier` | after the line of a source that gives no title, author, date or reference: its identifier, the one way left to tell it from another | "Its identifier is {id}." | "識別子: {id}。" |
| `claim.how_supports_direct` | how a source bears on a claim: it supports it, and speaks to it directly | "supports, directly" | "直接裏付けている" |
| `claim.how_supports_partial` | how a source bears on a claim | "supports, in part" | "一部を裏付けている" |
| `claim.how_supports_indirect` | how a source bears on a claim | "supports, indirectly" | "間接的に裏付けている" |
| `claim.how_challenges_direct` | how a source bears on a claim: it challenges it, and speaks to it directly | "challenges, directly" | "直接異議を示している" |
| `claim.how_challenges_partial` | how a source bears on a claim | "challenges, in part" | "一部に異議を示している" |
| `claim.how_challenges_indirect` | how a source bears on a claim | "challenges, indirectly" | "間接的に異議を示している" |
| `claim.judged_earlier` | beside a source or a status: it was judged on a wording the paragraph no longer has, until a reviewer confirms it | "Judged on an earlier wording." | "以前の文言に基づいて判断されたものです。" |
| `claim.status_heading` | the heading of a claim's status | "Status in this view" | "このビューでの状態" |
| `claim.status_accepted` | a claim's status | "This claim is accepted in this view." | "このビューでは、この主張は受け入れられています。" |
| `claim.status_contested` | a claim's status | "This claim is contested in this view." | "このビューでは、この主張には異論があります。" |
| `claim.status_unresolved` | a claim's status | "This claim is unresolved in this view." | "このビューでは、この主張は未解決です。" |
| `claim.status_unknown` | a claim's status: nobody has decided | "This claim has not been decided in this view." | "このビューでは、この主張はまだ決定されていません。" |
| `claim.decided_by` | under a status that was decided; `{proposal}` is the link to the proposal that decided it | "Decided by {proposal}." | "{proposal} によって決定されました。" |
| `claim.decided_link` | the link to that proposal | "the proposal that decided it" | "決定した提案" |
| `claim.decided_unlisted` | under a status that was decided, when the proposal is not among this wiki's records | "Decided by a proposal that this wiki's records do not hold." | "この Wiki の記録にない提案によって決定されました。" |
| `claim.none_heading` | the heading when an address names no claim of the wiki | "No such claim" | "そのような主張はありません" |
| `claim.none_body` | under it | "This wiki has no claim at that address, or it cannot be read now." | "この Wiki には、そのアドレスの主張がないか、現在は読み取れません。" |
| `why.heading` | the heading of that page | "Why is this here?" | "なぜここにあるのか" |
| `why.back` | on that page: the link back to the page; `{page}` is its title | "Back to {page}" | "{page} に戻る" |
| `title.views` | the title of the page that lists a wiki's views; `{wiki}` is the wiki's name | "Views · {wiki} · {product}" | "ビュー · {wiki} · {product}" |
| `views.heading` | the heading of the page that lists a wiki's views | "Views" | "ビュー" |
| `views.intro` | under that heading | "A view is a named version of the whole wiki. Readers see the default view unless they choose another one." | "ビューは、Wiki 全体の名前付きのバージョンです。読者は、別のビューを選ばない限り、既定のビューを見ます。" |
| `views.default_name` | what the wiki's default view is called wherever it is named; it has no other name | "the default view" | "既定のビュー" |
| `views.named` | a view by its name inside a sentence; `{view}` is the name | "the view “{view}”" | "ビュー「{view}」" |
| `views.default_note` | under the default view in the list | "Shown when no view is named." | "ビューを指定しないときに表示されます。" |
| `views.kind_experimental` | the kind of an alternative view: a working state | "Experimental" | "実験的" |
| `views.kind_interpretation` | the kind of an alternative view: a competing understanding | "Interpretation" | "解釈" |
| `views.kind_experimental_note` | under the kind experimental | "A working state. Its changes may be taken back into the view it was forked from, or dropped." | "作業中の状態です。その変更は、分岐元のビューに取り込まれることも、破棄されることもあります。" |
| `views.kind_interpretation_note` | under the kind interpretation | "A competing understanding, kept beside the default view." | "既定のビューとは別の理解を示すもので、既定のビューと並べて置かれています。" |
| `views.forked_from` | in the list: where an alternative view was forked from; `{view}` is a view named in words | "Forked from {view}." | "{view} から分岐しました。" |
| `views.no_origin` | in the list: a view the wiki has no record of making | "The wiki did not record where this view came from." | "このビューの出どころは、Wiki に記録されていません。" |
| `views.read_link` | in the list: the link that opens a view; `{view}` is the view named in words | "Read {view}" | "{view} を読む" |
| `views.compare_with_default` | in the list: the link that compares a view with the default view; `{view}` is the view named in words | "Compare {view} with the default view" | "{view} を既定のビューと比べる" |
| `views.omitted` | under the list when the wiki has more views than are listed; `{shown}` and `{omitted}` are numbers | "The first {shown} views are listed here; the other {omitted} are not shown." | "ここには最初の {shown} 件のビューを表示しています。残りの {omitted} 件は表示していません。" |
| `views.only_default` | under the list of a wiki that has only its default view | "This wiki has only its default view." | "この Wiki には既定のビューしかありません。" |
| `views.create_link` | beside the list, for a person who may create views: the link to the form | "Create a view" | "ビューを作成する" |
| `views.compare_link` | beside the list: the link to the page that compares two views | "Compare two views" | "2 つのビューを比べる" |
| `views.all_link` | on the about page: the link to the list of the wiki's views | "All views of this wiki" | "この Wiki のすべてのビュー" |
| `title.views_new` | the title of the form that creates a view; `{wiki}` is the wiki's name | "Create a view · {wiki} · {product}" | "ビューを作成 · {wiki} · {product}" |
| `views_new.heading` | the heading of the form that creates a view | "Create a view" | "ビューを作成" |
| `views_new.intro` | under that heading | "A view is a named version of the whole wiki, forked from a view that is already there. Anyone who may read it can propose a change in it. Creating a view is recorded: who made it, when, and what it was forked from." | "ビューは、すでにあるビューから分岐させた、Wiki 全体の名前付きのバージョンです。読める人なら誰でも、そのビューに変更を提案できます。ビューの作成は記録されます（作成した人、時刻、分岐元）。" |
| `views_new.name_label` | the label of the field for the new view's name | "Name" | "名前" |
| `views_new.name_hint` | under that field | "Lower-case letters, digits, dots, hyphens and underscores, starting with a letter or a digit; at most 64 characters." | "半角英小文字、数字、ドット、ハイフン、アンダースコア。先頭は英小文字か数字で、64 文字までです。" |
| `views_new.kind_legend` | the legend of the choice of what the new view is for | "What the view is for" | "このビューの目的" |
| `views_new.from_label` | the label of the choice of the view to fork from | "Fork it from" | "分岐元" |
| `views_new.submit` | the button that creates the view | "Create the view" | "ビューを作成する" |
| `views_new.problem_name_empty` | a problem: no name was given | "Give the view a name." | "ビューの名前を入力してください。" |
| `views_new.problem_name_start` | a problem: the name does not start with a lower-case letter or a digit | "A name starts with a lower-case letter or a digit." | "名前の先頭は、半角英小文字か数字にしてください。" |
| `views_new.problem_name_chars` | a problem: the name has a character a name may not have | "A name has only lower-case letters, digits, dots, hyphens and underscores, and neither two dots in a row nor a dot at the end." | "名前に使えるのは、半角英小文字、数字、ドット、ハイフン、アンダースコアだけです（ドットの連続や末尾のドットは使えません）。" |
| `views_new.problem_name_long` | a problem: the name is longer than 64 characters | "A name has at most 64 characters." | "名前は 64 文字までです。" |
| `views_new.problem_name_retired` | a problem: the name is one that would call a view better or more settled than another | "That name cannot be given to a view: it would say that this view is better or more settled than the others. Choose a name for what the view is about." | "その名前はビューに付けられません。このビューがほかより優れている、または確定していると読めてしまうためです。ビューの内容を表す名前を選んでください。" |
| `views_new.problem_kind` | a problem: no kind was chosen | "Choose what the view is for." | "このビューの目的を選んでください。" |
| `views_new.problem_from` | a problem: the view to fork from is not one of the wiki's views | "Choose a view that is there to fork it from." | "分岐元には、すでにあるビューを選んでください。" |
| `views_new.problem_taken` | a problem: a view of that name is already there | "A view with that name is already there. Choose another name." | "その名前のビューはすでにあります。ほかの名前を選んでください。" |
| `views_new.not_allowed` | under the outcome not allowed, for creating a view | "Your role in this wiki does not include creating views. Nothing was changed." | "この Wiki でのあなたの役割には、ビューを作成する権限がありません。何も変更していません。" |
| `views_new.busy` | under the outcome the wiki is busy, for creating a view | "Another change is being made to the wiki. Nothing was changed; try again in a moment." | "Wiki に別の変更を加えている最中です。何も変更していません。しばらくしてからもう一度お試しください。" |
| `views_new.too_many_heading` | the outcome of creating a view in a wiki that has as many as it may keep | "Too many views" | "ビューが多すぎます" |
| `views_new.too_many` | under that outcome; `{bound}` is the number | "This wiki already has {bound} open views, the most it keeps. Nothing was changed." | "この Wiki にはすでに {bound} 件のビューが開いており、これが上限です。何も変更していません。" |
| `views_new.retirement_heading` | the outcome of creating a view while a change to the wiki's keys is not finished | "Not created: a change to this wiki's keys is not finished" | "作成されませんでした: この Wiki の鍵の更新作業が完了していません" |
| `views_new.retirement` | under that outcome | "A change to this wiki's keys is not finished, so nothing new can be made in its history until the person who runs this wiki finishes or gives up that change. Nothing was changed. Tell that person; once it is finished or given up, create the view again." | "この Wiki の鍵の更新作業が完了していないため、この Wiki を運営している人がその作業を完了するか取りやめるまで、履歴に新しいものを作れません。何も変更していません。その人にお知らせください。完了または取りやめの後に、もう一度ビューを作成してください。" |
| `views_new.frozen_heading` | the outcome of creating a view on a wiki that retired a key while the server runs prikk 0.66.0 or later (transitional, until inklkunn 0.8.0) | "Not created: this wiki cannot take changes right now" | "作成されませんでした: この Wiki は現在、変更を受け付けられません" |
| `views_new.frozen` | under that outcome | "Nothing was changed. Tell the person who runs this wiki; once they have put it right, create the view again." | "何も変更していません。この Wiki を運営している人にお知らせください。対応が済んだら、もう一度ビューを作成してください。" |
| `views_new.failed_heading` | the outcome of creating a view that the history refused | "The view was not created" | "ビューは作成されませんでした" |
| `views_new.failed` | under that outcome | "The history did not accept the new view. Nothing was changed." | "履歴は、新しいビューを受け付けませんでした。何も変更していません。" |
| `views_new.uncertain` | under the outcome the result is not certain, for creating a view | "It is not known whether the view was made: the wiki's views could not be read afterwards, or the view is listed and the repository did not say that making it was finished. It may or may not be there. Look at the list of views before you try again, and tell the person who runs this server: the wiki may take no change until that person has looked at it." | "ビューができたかどうかは分かりません。作ったあとで Wiki のビューを読めなかったか、ビューは一覧にあるものの、作成が完了したことをリポジトリが示しませんでした。ビューができているかもしれませんし、できていないかもしれません。もう一度試す前にビューの一覧を確認し、このサーバーの管理者にお知らせください。その管理者が確認するまで、Wiki は変更を受け付けないことがあります。" |
| `views_new.not_kept_heading` | the outcome of opening the form on a server that cannot create views | "Creating views is not available on this server" | "このサーバーではビューを作成できません" |
| `views_new.not_kept` | under that outcome | "This server does not keep the record a new view needs, so no view can be created here yet. Nothing was changed." | "このサーバーには、新しいビューに必要な記録を保つ仕組みがないため、今はここでビューを作成できません。何も変更していません。" |
| `views_new.unconfigured_heading` | the outcome of creating a view on a server started without the means to sign | "Creating views is not set up on this server" | "このサーバーではビューの作成が設定されていません" |
| `views_new.unconfigured` | under that outcome | "This server is not set up to sign changes into the history, so no view can be created; tell the person who runs this server. Nothing was changed." | "このサーバーは変更に署名して履歴に記録する設定になっていないため、ビューを作成できません。何も変更していません。このサーバーの管理者にお知らせください。" |
| `title.compare` | the title of the page that compares two views; `{wiki}` is the wiki's name | "Compare views · {wiki} · {product}" | "ビューの比較 · {wiki} · {product}" |
| `compare.heading` | the heading of the page that compares two views | "Compare views" | "ビューの比較" |
| `compare.intro` | under that heading | "This lists where two views differ. It does not say which one is right." | "2 つのビューの違いを一覧にします。どちらが正しいかは示しません。" |
| `compare.a_label` | the label of the choice of the first view | "First view" | "1 つ目のビュー" |
| `compare.b_label` | the label of the choice of the second view | "Second view" | "2 つ目のビュー" |
| `compare.go` | the button that compares the two views chosen | "Compare" | "比べる" |
| `compare.pick_two` | a note when the two views chosen are one and the same | "Choose two different views to compare." | "異なる 2 つのビューを選んでください。" |
| `compare.pair` | the heading of a comparison; `{a}` and `{b}` are the two views named in words | "Comparing {a} and {b}" | "{a} と {b} の比較" |
| `compare.same` | under that heading when nothing differs | "The two views hold the same content." | "2 つのビューの内容は同じです。" |
| `compare.claims_heading` | the heading of the claims that differ | "Claims that differ" | "違いのある主張" |
| `compare.claims_none` | under it when no claim differs | "No claim differs between the two views." | "2 つのビューで違いのある主張はありません。" |
| `compare.claim_said_in` | a claim in the list, by the page it is said in; `{page}` is the page's title | "A claim said in {page}" | "{page} にある主張" |
| `compare.claim_unplaced` | a claim in the list that no page says now | "A claim that no page says" | "どのページにも書かれていない主張" |
| `compare.diff_wording` | what differs about a claim: the paragraphs it is said in read differently | "It is worded differently." | "文面が異なります。" |
| `compare.diff_status` | what differs about a claim: its status; `{a}` and `{b}` are statuses, `{va}` and `{vb}` the views | "Its status: {a} in {va}, {b} in {vb}." | "状態: {va} では {a}、{vb} では {b}。" |
| `compare.diff_sources` | what differs about a claim: the sources that bear on it, or how, or what they are | "Its sources differ." | "出典が異なります。" |
| `compare.only_in` | what differs about a claim or a page: only one view has it; `{view}` is that view named in words | "Only in {view}." | "{view} にだけあります。" |
| `compare.unreadable_in` | what differs about a claim: a view has a file for it that cannot be read; `{view}` is that view named in words | "Its file in {view} cannot be read, so nothing is said of it there." | "{view} にあるこの主張のファイルは読めないため、そこでの状態は示せません。" |
| `compare.status_accepted` | a claim's status in a comparison | "accepted" | "受け入れられている" |
| `compare.status_contested` | a claim's status in a comparison | "contested" | "異論あり" |
| `compare.status_unresolved` | a claim's status in a comparison | "unresolved" | "未解決" |
| `compare.status_unknown` | a claim's status in a comparison: nobody decided | "not decided" | "未決定" |
| `compare.claims_omitted` | under the list of claims when more differ than are listed; `{shown}` and `{omitted}` are numbers | "{shown} claims are listed; {omitted} more also differ and are not shown." | "{shown} 件の主張を表示しています。違いのある主張がほかに {omitted} 件ありますが、表示していません。" |
| `compare.pages_heading` | the heading of the pages that differ | "Pages that differ" | "違いのあるページ" |
| `compare.pages_none` | under it when no page differs | "No page differs between the two views." | "2 つのビューで違いのあるページはありません。" |
| `compare.page_differs` | a page in the list that both views have and read differently | "The page differs." | "ページの内容が異なります。" |
| `compare.page_link` | a page in the list: the link to how the page differs; `{page}` is its title | "How {page} differs" | "{page} の違い" |
| `compare.pages_omitted` | under the list of pages when more differ than are listed; `{shown}` and `{omitted}` are numbers | "{shown} pages are listed; {omitted} more also differ and are not shown." | "{shown} 件のページを表示しています。違いのあるページがほかに {omitted} 件ありますが、表示していません。" |
| `compare.back` | the link from a comparison to the list of views | "All views" | "ビューの一覧" |
| `title.compare_page` | the title of the page that shows how one page differs between two views; `{page}` is its title | "{page}: how it differs · {wiki} · {product}" | "{page}: 違い · {wiki} · {product}" |
| `compare.page_heading` | the heading of that page; `{title}` is the page's title | "{title}: how it differs between two views" | "{title}: 2 つのビューでの違い" |
| `compare.page_range` | under that heading; `{a}` and `{b}` are the two views named in words | "Lines marked removed are in {a} only; lines marked added are in {b} only." | "「削除」の行は {a} だけに、「追加」の行は {b} だけにあります。" |
| `compare.page_read` | on that page: the link to read the page in one view; `{page}` is its title, `{view}` the view named in words | "Read {page} in {view}" | "{view} で {page} を読む" |
| `compare.page_back` | on that page: the link back to the comparison | "Back to the comparison" | "比較に戻る" |
| `compare.page_absent` | on that page: the page is in neither view | "Neither view has this page." | "どちらのビューにもこのページはありません。" |
| `claim.others_heading` | the heading of the section of a claim's page that names the views where it reads differently | "Other views" | "ほかのビュー" |
| `claim.others_none` | under that heading when no other view reads the claim differently | "No other view reads this claim differently." | "この主張の内容が異なるほかのビューはありません。" |
| `claim.others_compare` | in that section: the link that compares this view with another; `{view}` is the other view named in words | "Compare with {view}" | "{view} と比べる" |
| `claim.others_limit` | in that section when the wiki has more views than are checked here; `{shown}` is a number | "Only {shown} other views are checked on this page; compare views to see the others." | "このページで調べるほかのビューは {shown} 件までです。そのほかのビューは、ビューの比較で確かめてください。" |
| `claim.others_unchecked` | in that section when some views could not be read just now | "Some views could not be read just now, so they are not listed here." | "今は読めなかったビューがあるため、ここには載せていません。" |
| `title.why` | the title of that page; `{page}` is the page's title, `{wiki}` the wiki's name | "Why is this here? {page} · {wiki} · {product}" | "なぜここにあるのか: {page} · {wiki} · {product}" |
| `why.intro` | under the heading of that page; `{page}` is the page's title | "Where each paragraph of {page} came from, as far as the page's history says. Every paragraph here can be linked to." | "{page} の各段落がどこから来たのかを、このページの履歴の範囲で示します。ここにある各段落には、それぞれリンクできます。" |
| `why.history_link` | on that page: the link to the page's history; `{page}` is its title | "The whole history of {page}" | "{page} の履歴全体" |
| `why.bounded` | on that page: the changes read stopped at the bounds the history page has, with the number read | "Only the latest {count} change to this page was read here. There are older changes, and what came before is not shown." / "Only the latest {count} changes to this page were read here. There are older changes, and what came before them is not shown." | "このページの変更のうち、最新の {count} 件だけをここで読みました。それより古い変更があり、その前のことは示されません。" |
| `why.bounded_none` | on that page: the bounds ended the reading before any change to the page was met | "No change to this page was found among the latest changes of this wiki that one request can read. There are older changes, and they are not shown." | "一度のリクエストで読めるこの Wiki の最新の変更の中に、このページの変更は見つかりませんでした。それより古い変更があり、示されません。" |
| `why.spent_none` | on that page: the work one request may spend ended the reading before any change to the page was read (a read that stopped later is `why.bounded`, with the number of changes it did read) | "The work one request may spend on this page was used up before any change to it could be read. There are changes, and they are not shown." | "一度のリクエストでこのページに使える処理量を、このページの変更を一件も読まないうちに使い切りました。変更はありますが、示されません。" |
| `why.unfollowed` | on that page: the reading ended for a reason other than the bounds | "The history of this page could not be followed to its start: an earlier version could not be read, or the history lists no change that wrote the page. What is said below holds only for the changes that were read." | "このページの履歴を最初までたどれませんでした。古い版を読めなかったか、このページを書いた変更が履歴に載っていません。以下は、読めた変更についてだけ言えることです。" |
| `why.left_out` | on that page, after the list: the paragraphs beyond the most one page follows | "{count} more paragraph is not followed: only the first {limit} paragraphs of a page are." / "{count} more paragraphs are not followed: only the first {limit} paragraphs of a page are." | "さらに {count} 件の段落はたどっていません。1 ページでたどるのは最初の {limit} 件の段落までです。" |
| `why.paragraphs_heading` | the heading of the list of the page's paragraphs | "Paragraphs" | "段落" |
| `why.no_paragraphs` | in place of that list | "This page has no paragraphs." | "このページには段落がありません。" |
| `why.paragraph_label` | the link to one paragraph of the list, which is also its anchor; `{n}` is its place in the page | "Paragraph {n}" | "段落 {n}" |
| `why.written_unchanged` | under a paragraph followed through its anchor; `{change}` is the link to the change | "Written in {change}. Not changed since." | "{change} で書かれました。それ以降は変更されていません。" |
| `why.last_changed` | under a paragraph followed through its anchor | "Last changed in {change}." | "最後に変更されたのは {change} です。" |
| `why.first_written` | under a paragraph followed through its anchor | "First written in {change}." | "最初に書かれたのは {change} です。" |
| `why.first_before` | under a paragraph whose first writing was not reached | "First written before the oldest change read here." | "ここで読んだ最も古い変更より前に書かれました。" |
| `why.unchanged_read` | under a paragraph that none of the changes read changed | "Not changed in the changes read here." | "ここで読んだ変更の中では、変更されていません。" |
| `why.found_written_unchanged` | under a paragraph traced by matching the text | "Earliest wording found in {change}. No change to it was found since." | "最も古い文言が見つかったのは {change} です。それ以降の変更は見つかりませんでした。" |
| `why.found_last` | under a paragraph traced by matching the text | "Latest change found in {change}." | "見つかった最新の変更は {change} です。" |
| `why.found_first` | under a paragraph traced by matching the text | "Earliest wording found in {change}. No earlier wording matches it." | "最も古い文言が見つかったのは {change} です。それより前に一致する文言は見つかりませんでした。" |
| `why.basis_anchor` | under a paragraph: how it was followed | "Followed through its anchor: in every change read, the one paragraph with this anchor is this paragraph." | "アンカーでたどりました。読んだすべての変更で、このアンカーを持つ段落はこの段落ただ一つです。" |
| `why.basis_text` | under a paragraph: how it was followed, where no anchor carries it | "Traced by matching the text. Nothing carries this paragraph through every change but its words, so each earlier wording was found by comparing text. If several paragraphs were reworded at once, it may be a different paragraph." | "文面の一致でたどりました。この段落を全変更にわたって結びつけるものは文面しかないため、以前の文言は文を比べて見つけています。複数の段落が同時に書き換えられた場合は、別の段落をたどっているかもしれません。" |
| `why.changes_heading` | the heading of the list of the changes the paragraphs name | "Changes read" | "読んだ変更" |
| `why.changes_none` | under it when there is none | "No change to this page was read." | "このページの変更は読んでいません。" |
| `why.change_open` | a change in that list: the link to the change's own page | "See change {number} in the history" | "履歴で変更 {number} を見る" |
| `why.proposal` | a change in that list: the proposal its message names, linked by its summary | "Made from the proposal {proposal}." | "提案 {proposal} から作られた変更です。" |
| `why.proposal_named` | a change in that list whose message names a proposal that the acceptance records do not tie to it: the proposal, linked by its summary, as the message names it and no more | "The message of this change names the proposal {proposal}." | "この変更のメッセージは、提案 {proposal} を示しています。" |
| `why.proposal_unlisted` | a change in that list whose proposal cannot be shown | "The message of this change names a proposal that is not among the records of this wiki that you may read." | "この変更のメッセージが示す提案は、あなたが読めるこの Wiki の記録にありません。" |
| `why.proposal_unconfirmed` | a change in that list whose message names a proposal that the acceptance records do not tie to it | "This wiki's records do not show that this proposal was accepted as this change, so its review is not shown here." | "この提案がこの変更として受け入れられたことは、この Wiki の記録からは確認できないため、そのレビューはここに示しません。" |
| `why.review_heading` | a change in that list: the heading of what was said about the proposal | "Review" | "レビュー" |
| `why.review_none` | under it when there is nothing | "Nobody commented or decided on this proposal." | "この提案にコメントや決定をした人はいません。" |
| `why.decision_words` | after a decision, when the reviewer wrote words with it | "They wrote: “{text}”" | "次のように書き添えました: 「{text}」" |
| `why.comment` | a comment in the review | "{author} commented, on revision {number}: “{text}”" | "{author} が修正版 {number} についてコメントしました: 「{text}」" |
| `why.review_more` | after the review, when it is longer than one page of this kind shows | "{count} more item of the review is on the proposal's page." / "{count} more items of the review are on the proposal's page." | "レビューのうちさらに {count} 件は提案のページにあります。" |
| `why.sources_heading` | a change in that list: the heading of what the proposer wrote in the proposal's own *Sources* field (shown only when the field is not empty; the sources attached to the claim are on its page) | "The proposal's Sources field" | "提案の「出典」欄" |
| `why.attached_heading` | a change in that list: the heading of the source files that change created (shown only when it created some, or when they could not all be listed) | "Sources attached in this change" | "この変更で付けられた出典" |
| `why.attached_no_reference` | under it: a source whose file gives no reference, in the place of the reference | "A source that gives no reference" | "参照先が書かれていない出典" |
| `why.attached_cited` | after a source in that list, when a claim cites it: the way to its line on that claim's page (a source has no page of its own) | "See it on the page of a claim that cites it" | "この出典を引用している主張のページで見る" |
| `why.attached_too_large` | under it: the change is too large for prikk's report to list what it created, so what it attached is not known | "This change is too large for the sources it attached to be listed." | "この変更は大きすぎるため、付けられた出典を一覧にできません。" |
| `why.attached_unreadable` | under it: source files the change created that cannot be read as a source (never shown) | "{count} source file added in this change cannot be read." / "{count} source files added in this change cannot be read." | "この変更で追加された出典のファイルのうち {count} 件は読み取れません。" |
| `why.attached_hidden` | under that heading: the change's text is hidden by moderation, so the sources it attached are not read or listed (its tombstone follows) | "The sources this change attached are hidden by moderation." | "この変更で追加された出典は、モデレーションにより非表示になっています。" |
| `why.attached_more` | under it: source files beyond the number one change or one request reads | "{count} more source attached in this change is not listed here." / "{count} more sources attached in this change are not listed here." | "この変更で付けられた出典のうちさらに {count} 件は、ここには示していません。" |
| `parts.attach` | the link after a paragraph in the list of parts: the form that attaches a source to it | "Attach a source" | "出典を付ける" |
| `parts.challenge` | the link after a paragraph in the list of parts: the form that adds a source that speaks against it | "Challenge this" | "これに異議を示す" |
| `parts.attach_for` | the name a screen reader says for that link; `{number}` is the number of the part | "Attach a source to part {number}" | "部分 {number} に出典を付ける" |
| `parts.challenge_for` | the name a screen reader says for that link; `{number}` is the number of the part | "Challenge this: part {number}" | "これに異議を示す: 部分 {number}" |
| `title.attach` | the title of the form that attaches a source to a paragraph | "Attach a source to {page} · {wiki} · {product}" | "{page} に出典を付ける · {wiki} · {product}" |
| `title.challenge` | the title of the form that adds a source that speaks against a paragraph | "Challenge a part of {page} · {wiki} · {product}" | "{page} の一部に異議を示す · {wiki} · {product}" |
| `attach.heading_supports` | the heading of the form that attaches a source | "Attach a source to {page}" | "{page} に出典を付ける" |
| `attach.heading_challenges` | the heading of the form that adds a source that speaks against a paragraph | "Challenge a part of {page}" | "{page} の一部に異議を示す" |
| `attach.intro_supports` | under the heading of the form that attaches a source | "A source is what a statement rests on: a book, an article, a record, a person's account. Attaching one records this paragraph as a claim, so that others can see what it rests on. You can also change the words of the paragraph; the change and the source go in one proposal." | "出典とは、ある記述のよりどころとなるものです。本、記事、記録、人の証言などがあります。出典を付けると、この段落が主張として記録され、何をよりどころにしているかをほかの人が見られるようになります。段落の文章も変更できます。文章の変更と出典は、一つの提案にまとめられます。" |
| `attach.intro_challenges` | under the heading of the form that adds a source that speaks against a paragraph | "A challenging source speaks against a statement, or against part of it. Adding one records this paragraph as a claim and shows what is said against it. You can also change the words of the paragraph; the change and the source go in one proposal." | "異議を示す出典は、ある記述、またはその一部に反することを述べています。追加すると、この段落が主張として記録され、何がそれに反して述べられているかが示されます。段落の文章も変更できます。文章の変更と出典は、一つの提案にまとめられます。" |
| `attach.claim_exists` | in that form, when the paragraph is a claim already | "This paragraph is a claim already. The source is added to it." | "この段落はすでに主張として記録されています。出典はその主張に追加されます。" |
| `attach.legend` | the legend of the group of fields that describe the source | "The source" | "出典" |
| `attach.label_kind` | the label of the choice of what kind of source it is | "What kind of source it is" | "出典の種類" |
| `attach.kind_primary` | a kind of source in that choice | "A first-hand source" | "一次資料" |
| `attach.kind_secondary` | a kind of source in that choice | "A source about first-hand sources" | "一次資料について述べた資料" |
| `attach.kind_observational` | a kind of source in that choice | "A record of an observation" | "観察の記録" |
| `attach.kind_computational` | a kind of source in that choice | "The result of a computation" | "計算の結果" |
| `attach.kind_anecdotal` | a kind of source in that choice | "A person's account of what they saw or heard" | "見聞きしたことについての本人の話" |
| `attach.kind_other` | a kind of source in that choice | "Another kind" | "その他" |
| `attach.label_title` | the label of the source's title | "Title" | "タイトル" |
| `attach.label_author` | the label of the source's author or publisher | "Author or publisher" | "著者または発行者" |
| `attach.label_date` | the label of the source's date | "Date, as written" | "日付（書かれているとおり）" |
| `attach.hint_date` | under that field | "A year, a season or a day, as the source gives it." | "出典に書かれているとおりに、年、季節、日などを書いてください。" |
| `attach.label_ref_form` | the label of the choice of how the source is referred to | "How you refer to it" | "参照の方法" |
| `attach.ref_url` | a way to refer to a source in that choice | "A web address" | "ウェブのアドレス" |
| `attach.ref_doi` | a way to refer to a source in that choice | "A DOI" | "DOI" |
| `attach.ref_isbn` | a way to refer to a source in that choice | "An ISBN" | "ISBN" |
| `attach.ref_page` | a way to refer to a source in that choice | "A page in this wiki" | "この Wiki のページ" |
| `attach.ref_citation` | a way to refer to a source in that choice | "A citation in words" | "文章で書いた引用情報" |
| `attach.label_ref` | the label of the reference itself | "The reference" | "参照先" |
| `attach.hint_ref` | under that field | "Leave it empty if the title says enough. A web address starts with https or http and has no spaces in it." | "タイトルだけで足りるときは空のままで構いません。ウェブのアドレスは https または http で始め、空白を含めないでください。" |
| `attach.label_bearing` | the label of the choice of how directly the source speaks to the paragraph | "How directly the source speaks to this paragraph" | "出典がこの段落にどの程度直接ふれているか" |
| `attach.bearing_direct` | a choice in that list | "It speaks to the whole of it" | "段落全体にふれている" |
| `attach.bearing_partial` | a choice in that list | "It speaks to part of it" | "段落の一部にふれている" |
| `attach.bearing_indirect` | a choice in that list | "It speaks to it only by implication" | "暗にふれている" |
| `attach.label_note` | the label of the note on the source | "A note (optional)" | "メモ（任意）" |
| `attach.hint_note` | under that field | "Where to look in the source, or what it says." | "出典のどこを見ればよいか、または何が書かれているか。" |
| `attach.label_claim_kind` | the label of the choice of what kind of statement the paragraph is | "What kind of statement this paragraph is" | "この段落はどんな種類の記述か" |
| `attach.claim_kind_hint` | under that choice | "Say what you can. “Not said” is fine." | "わかる範囲で選んでください。「未記入」でも構いません。" |
| `attach.claim_kind_observation` | a kind of statement in that choice | "An observation" | "観察" |
| `attach.claim_kind_interpretation` | a kind of statement in that choice | "An interpretation" | "解釈" |
| `attach.claim_kind_hypothesis` | a kind of statement in that choice | "A hypothesis" | "仮説" |
| `attach.claim_kind_opinion` | a kind of statement in that choice | "An opinion" | "意見" |
| `attach.claim_kind_decision` | a kind of statement in that choice | "A decision" | "決定" |
| `attach.claim_kind_policy` | a kind of statement in that choice | "A policy" | "方針" |
| `attach.claim_kind_question` | a kind of statement in that choice | "A question" | "問い" |
| `attach.claim_kind_unknown` | a kind of statement in that choice | "Not said" | "未記入" |
| `attach.no_paragraph` | a problem: the part that was edited has no paragraph to attach a source to | "The part you edited has no paragraph a source can be attached to." | "編集した部分には、出典を付けられる段落がありません。" |
| `attach.page_unreadable` | a problem: the information at the top of the page cannot be read | "The information at the top of this page cannot be read, so the page cannot be given the identifier a claim needs." | "このページの先頭の情報を読み取れないため、主張に必要な識別子をページに付けられません。" |
| `attach.several_claims` | a problem: more than one claim is recorded for the paragraph | "More than one claim is recorded for this paragraph, and this form cannot tell which the source is for." | "この段落には複数の主張が記録されており、このフォームでは出典がどれのためのものかを判断できません。" |
| `attach.full` | a problem: the claim has as many sources as a claim may have | "This claim already has as many sources as one claim may have." | "この主張の出典は、すでに上限の数に達しています。" |
| `attach.says_nothing` | a problem: the source has neither a title nor a reference | "A source needs a title or a reference." | "出典にはタイトルか参照先が必要です。" |
| `attach.too_long` | a problem: a text of the source is too long; `{limit}` is the most characters | "A text in the source is longer than {limit} characters." | "出典の文章が {limit} 文字を超えています。" |
| `attach.control` | a problem: a text of the source holds a character that cannot be kept | "A text in the source holds a character that cannot be kept, such as a line break." | "出典の文章に、改行など、保存できない文字が含まれています。" |
| `attach.not_web` | a problem: a web address is not one | "A web address has to start with https or http and have no spaces in it." | "ウェブのアドレスは https または http で始め、空白を含めないでください。" |
| `attach.unwritable` | a problem: what was made could not be read back | "The source could not be written down. Nothing was changed; try again." | "出典を書き込めませんでした。何も変更していません。もう一度お試しください。" |
| `curate.not_a_day` | a problem: a date is not written as a day | "A date has to be written year, month, day, like 2026-11-04." | "日付は 2026-11-04 のように、年、月、日の順に書いてください。" |
| `curate.unknown_source` | a problem: the claim does not cite a source that the form names | "The claim does not cite one of the sources in the form. Open the form again." | "この主張は、フォームにある出典の一つを引用していません。フォームを開き直してください。" |
| `curate.no_wording` | a problem: the claim is said nowhere now | "The claim is not said in any paragraph now, so there is no wording to judge a source or a status on." | "この主張はいま、どの段落にも書かれていないため、出典や扱いを判断するための文言がありません。" |
| `curate.day_not_come` | a problem: a date given as the day a source was looked at has not come in any timezone (after today's date in UTC+14); `{title}` is the source's title (or the words for a source without one), `{id}` its whole id (which tells apart two sources of one title; in `<code>` on the form), `{day}` the day as written | "Source: {title} ({id}). The day {day} has not come yet in any timezone, so no one can have looked on it. Write the day it was looked at, or leave the date empty." | "出典: {title}（{id}）。{day} は、世界のどのタイムゾーンでもまだ来ていない日のため、その日に確認できた人はいません。確認した日を書くか、日付を空にしてください。" |
| `propose.claim_held_one` | above the text of a paragraph that has sources attached | "Others rely on this paragraph: sources are attached to it. Its marker is kept for you, so just edit the words." | "この段落には出典が付いていて、ほかの人が頼りにしています。目印はこちらで保っておくので、文章だけを編集してください。" |
| `propose.claim_held_many` | above a text that holds paragraphs that have sources attached | "Some paragraphs here have sources attached, and others rely on them. Their markers are kept for you as long as you leave their words as they are. To reword one of them, change that part on its own." | "ここには出典が付いていて、ほかの人が頼りにしている段落があります。その段落の文章をそのままにしている間は、目印はこちらで保っておきます。その段落の文章を変えるときは、その部分だけを単独で変更してください。" |
| `propose.claim_lost` | a problem: the text leaves out a paragraph that has sources attached; `{excerpt}` is how it begins | "The paragraph that begins “{excerpt}” has sources attached, and this change leaves it out. To reword it, change that part on its own. To remove it, tick the box below." | "「{excerpt}」で始まる段落には出典が付いていますが、この変更ではその段落がなくなります。文章を変えたいときは、その部分だけを単独で変更してください。削除するときは、下の欄にチェックを入れてください。" |
| `propose.claim_drop_legend` | the legend of the box that confirms the removal of a paragraph that has sources attached | "Paragraphs you are removing" | "削除する段落" |
| `propose.claim_drop` | the box that confirms that removal; `{excerpt}` is how the paragraph begins | "Remove “{excerpt}”. It stops being where its claim is said, and the reviewer will see that." | "「{excerpt}」を削除する。この段落は主張が書かれている場所ではなくなり、レビュアーにもそのことが示されます。" |
| `know.heading` | the heading of the list of what a proposal does to claims and sources | "Claims and sources in this proposal" | "この提案での主張と出典" |
| `know.claim_made` | a line of that list: a claim is recorded; `{claim}` is the claim, named by an excerpt of a paragraph it is said in (or its identifier when none is found), (see `know.subject_claim_id`), `{kind}` what kind of statement, `{count}` in how many places it is said, `{standing}` its community status | "Records the claim {claim} ({kind}), said in {count} place. Its community status: {standing}." / "Records the claim {claim} ({kind}), said in {count} places. Its community status: {standing}." | "主張 {claim} を記録します（{kind}）。{count} か所に書かれています。コミュニティでの扱い: {standing}。" |
| `know.cite` | under that line, and for a claim's sources; `{source}` is the source's name, set apart | "Cites the source {source}: it {relation} the claim {bearing}, judged on the wording it has in this proposal's result." | "出典 {source} を引用します: {relation}（{bearing}）。この提案を反映した後の主張の文言に基づく判断です。" |
| `know.cite_unjudged` | the same line, when the link is judged on a wording the claim does not have in the proposal's result (a draft: it cannot be sent as it is); `{source}` is the source's name, set apart | "Cites the source {source}: it {relation} the claim {bearing}, judged on a wording the claim does not have in this proposal's result." | "出典 {source} を引用します: {relation}（{bearing}）。この提案を反映した後の主張にはない文言に基づく判断です。" |
| `know.source_recorded` | a line of that list: a source is recorded; `{source}` is its name (title, author, date), set apart, `{kind}` what kind | "Records the source {source} ({kind})." | "出典 {source} を記録します（{kind}）。" |
| `know.claim_changed` | a line of that list: a claim that exists is changed, the changes follow; `{claim}` is the claim, named as in `know.claim_made` | "Changes the claim {claim}:" | "主張 {claim} を変更します:" |
| `know.source_changed` | a line of that list: a source that exists is changed, the changes follow; `{source}` is its name as the wiki has it, set apart | "Changes the source {source}:" | "出典 {source} を変更します:" |
| `know.removed_claim` | a line of that list; `{claim}` is the claim, named as in `know.claim_made` | "Removes the claim {claim}." | "主張 {claim} を削除します。" |
| `know.removed_source` | a line of that list; `{source}` is its name, set apart | "Removes the source {source}." | "出典 {source} を削除します。" |
| `know.unreadable` | a line of that list: a file is not in the form the wiki reads; `{file}` is its name, `{reason}` says which rule | "The file {file} in this proposal is not in the form the wiki reads. {reason}" | "この提案のファイル {file} は、Wiki が読める形になっていません。{reason}" |
| `know.change_kind` | under a changed claim | "The kind of statement becomes {kind}." | "記述の種類が {kind} になります。" |
| `know.change_lifecycle` | under a changed claim | "Where it stands in its life becomes: {lifecycle}." | "主張の段階が「{lifecycle}」になります。" |
| `know.change_standing` | under a changed claim: its community status changes | "Its community status changes from {from} to {to}." | "コミュニティでの扱いが「{from}」から「{to}」に変わります。" |
| `know.change_said` | under a changed claim; `{paragraph}` is the paragraph, named by its page and an excerpt of its words (see `know.subject_paragraph`) | "It is said in one more paragraph: {paragraph}." | "もう一つの段落にも書かれることになります: {paragraph}。" |
| `know.change_unsaid` | under a changed claim: a paragraph stops being where it is said; `{paragraph}` is the paragraph, named by its page and an excerpt of its words (see `know.subject_paragraph`) | "It is no longer said in the paragraph {paragraph}: the paragraph is removed, or the claim lets it go." | "段落 {paragraph} には書かれなくなります。段落が削除されるか、主張がその段落から外れます。" |
| `know.change_related` | under a changed claim; `{other}` is the other claim, named as in `know.claim_made`, `{relation}` says how it relates to it | "A relation to the claim {other} is added: {relation}." | "主張 {other} との関係が加わります: {relation}。" |
| `know.change_unrelated` | under a changed claim | "A relation to the claim {other} is removed: {relation}." | "主張 {other} との関係がなくなります: {relation}。" |
| `know.change_uncited` | under a changed claim; `{source}` is the source's name, set apart | "It no longer cites the source {source}." | "出典 {source} を引用しなくなります。" |
| `know.change_recited` | under a changed claim: how a source it cites speaks to it changes | "The source {source}, which it cites, now {relation} it {bearing}." | "引用している出典 {source} と主張の関係が変わります: {relation}（{bearing}）。" |
| `know.change_noted` | under a changed claim | "The note on the source {source}, which it cites, changes." | "引用している出典 {source} のメモが変わります。" |
| `know.source_change_kind` | under a changed source | "Its kind becomes {kind}." | "種類が {kind} になります。" |
| `know.source_change_identity` | under a changed source; `{identity}` is its name as it becomes (title, author, date), set apart | "Who or what it is, as written, becomes {identity}." | "書かれている出典の名前や著者などが {identity} になります。" |
| `know.source_change_reference` | under a changed source; `{form}` is how the reference is written, `{reference}` the reference | "Where it is found becomes ({form}): {reference}." | "参照先が {reference}（{form}）になります。" |
| `know.source_change_snapshot` | under a changed source | "The copy kept of it changes." | "保存されている写しが変わります。" |
| `know.source_change_reviewed` | under a changed source; `{day}` is the day | "Last checked on {day}." | "最後に確認した日が {day} になります。" |
| `know.source_change_unreviewed` | under a changed source | "It is no longer marked as checked." | "確認済みの印がなくなります。" |
| `know.source_change_availability` | under a changed source | "Whether it can be had becomes: {availability}." | "入手できるかどうかが「{availability}」になります。" |
| `know.source_change_superseded` | under a changed source, and under a recorded one that says it is replaced; `{source}` is the source's name, set apart | "It is now replaced by the source {source}." | "出典 {source} に置き換えられます。" |
| `know.is_curation` | on a proposal that changes claims and sources and no page | "This is a curation proposal: it changes claims and sources and no page." | "これはキュレーション提案です。主張と出典を変更し、ページは変更しません。" |
| `know.not_curation` | on a proposal that sets what only a curation proposal may set | "This proposal sets a community status, a review date or an availability, changes or removes a source link a claim already has, or changes a source that was checked in its title, author, date, reference or the source that replaces it, which only a curation proposal may do. It cannot be accepted as it is." | "この提案はコミュニティでの扱い、確認日、入手できるかどうかを設定するか、主張がすでに持つ出典との結びつきを変更・削除するか、確認済みの出典のタイトル・著者・日付・参照先・置き換え先の出典を変更していますが、これができるのはキュレーション提案だけです。このままでは受け入れられません。" |
| `know.not_judged` | on a proposal that sets or changes a judgement (a source link's or the community status) judged on a wording the claim does not have in the result | "This proposal sets or changes a judgement on a claim (a source link's or the community status), judged on a wording that no paragraph of that claim has once the proposal is made. It cannot be accepted as it is." | "この提案は主張に対する判断（出典との結びつきまたはコミュニティでの扱い）を設定または変更していますが、その判断は、提案を反映した後のその主張のどの段落にもない文言に基づいています。このままでは受け入れられません。" |
| `know.kind_observation` | a kind of statement, inside a sentence | "an observation" | "観察" |
| `know.kind_interpretation` | a kind of statement, inside a sentence | "an interpretation" | "解釈" |
| `know.kind_hypothesis` | a kind of statement, inside a sentence | "a hypothesis" | "仮説" |
| `know.kind_opinion` | a kind of statement, inside a sentence | "an opinion" | "意見" |
| `know.kind_decision` | a kind of statement, inside a sentence | "a decision" | "決定" |
| `know.kind_policy` | a kind of statement, inside a sentence | "a policy" | "方針" |
| `know.kind_question` | a kind of statement, inside a sentence | "a question" | "問い" |
| `know.kind_unknown` | a kind of statement, inside a sentence | "kind not said" | "種類は未記入" |
| `know.source_primary` | a kind of source, inside a sentence | "first-hand" | "一次資料" |
| `know.source_secondary` | a kind of source, inside a sentence | "about first-hand sources" | "一次資料について述べた資料" |
| `know.source_observational` | a kind of source, inside a sentence | "a record of an observation" | "観察の記録" |
| `know.source_computational` | a kind of source, inside a sentence | "the result of a computation" | "計算の結果" |
| `know.source_anecdotal` | a kind of source, inside a sentence | "a person's account" | "本人の話" |
| `know.source_other` | a kind of source, inside a sentence | "of another kind" | "その他の種類" |
| `know.supports` | how a source relates to a claim, inside a sentence | "supports" | "裏付ける" |
| `know.challenges` | how a source relates to a claim, inside a sentence | "challenges" | "異議を示す" |
| `know.directly` | how directly a source speaks to a claim, inside a sentence | "directly" | "直接" |
| `know.in_part` | how directly a source speaks to a claim, inside a sentence | "in part" | "部分的に" |
| `know.by_implication` | how directly a source speaks to a claim, inside a sentence | "by implication" | "間接的に" |
| `know.life_proposed` | where a claim stands in its life, inside a sentence | "put forward" | "提示された" |
| `know.life_adopted` | where a claim stands in its life, inside a sentence | "taken up" | "取り上げられた" |
| `know.life_retired` | where a claim stands in its life, inside a sentence | "retired" | "役目を終えた" |
| `know.life_unknown` | where a claim stands in its life, inside a sentence | "not said" | "未記入" |
| `know.standing_accepted` | a claim's community status, inside a sentence | "accepted" | "受け入れられている" |
| `know.standing_contested` | a claim's community status, inside a sentence | "contested" | "異論がある" |
| `know.standing_unresolved` | a claim's community status, inside a sentence | "unresolved" | "未解決" |
| `know.standing_unknown` | a claim's community status, inside a sentence | "not decided" | "未決定" |
| `know.available` | whether a source can be had, inside a sentence | "it can be had" | "入手できる" |
| `know.unavailable` | whether a source can be had, inside a sentence | "it cannot be had" | "入手できない" |
| `know.availability_unknown` | whether a source can be had, inside a sentence | "not known" | "不明" |
| `know.rel_refines` | how a claim relates to another, inside a sentence | "refines" | "より詳しく述べている" |
| `know.rel_supersedes` | how a claim relates to another, inside a sentence | "replaces" | "置き換える" |
| `know.rel_contradicts` | how a claim relates to another, inside a sentence | "is at odds with" | "食い違っている" |
| `know.rel_split_from` | how a claim relates to another, inside a sentence | "came out of" | "この主張がそこから分かれた" |
| `know.rel_merged_into` | how a claim relates to another, inside a sentence | "was joined into" | "この主張がそこに統合された" |
| `title.curate` | the title of the form that curates a claim | "Curate a claim · {wiki} · {product}" | "主張をキュレーションする · {wiki} · {product}" |
| `curate.heading` | the heading of that form | "Curate a claim" | "主張をキュレーションする" |
| `curate.intro` | under the heading of that form | "A curation proposal changes how a claim stands, how its sources bear on it, and when its sources were last checked. It changes no page. Nothing changes until someone who is allowed to takes it into the history; a community status is set this way and no other." | "キュレーション提案は、主張の扱い、出典が主張にどうかかわるか、出典を最後に確認した日を変更します。ページは変更しません。権限のある人が履歴に取り込むまで何も変わりません。コミュニティでの扱いは、この方法でのみ設定されます。" |
| `curate.wording` | under that: how the claim is said now; `{words}` is the paragraph's words | "It is said as: “{words}”" | "現在の文言: 「{words}」" |
| `curate.wording_none` | under that, when the claim is said in no paragraph now | "It is not said in any paragraph now." | "この主張は現在、どの段落にも書かれていません。" |
| `curate.label_status` | the label of the choice of the community status | "Community status" | "コミュニティでの扱い" |
| `curate.status_hint` | under that choice | "What the community has decided about this claim. It is set by this proposal, once someone accepts it." | "この主張についてコミュニティが決めたこと。この提案が受け入れられたときに設定されます。" |
| `curate.earlier` | beside a status or a source that was judged on a wording the claim no longer has | "This was judged on an earlier wording of the claim." | "これは、この主張の以前の文言に基づいて判断されたものです。" |
| `curate.source_legend` | the legend of the group of fields about one source; `{title}` is its title | "Source: {title}" | "出典: {title}" |
| `curate.source_untitled` | in place of the title of a source that has none | "a source without a title" | "タイトルのない出典" |
| `curate.label_relation` | the label of the choice of how a source relates to the claim | "How it relates to the claim" | "主張との関係" |
| `curate.label_bearing` | the label of the choice of how directly a source speaks to the claim | "How directly it speaks to the claim" | "主張にどの程度直接ふれているか" |
| `curate.label_reviewed` | the label of the day a person last checked the source | "Last checked on (year-month-day)" | "最後に確認した日（年-月-日）" |
| `curate.reviewed_hint` | under that field | "Set by a person who checked it. Leave it empty if nobody has." | "確認した人が設定します。誰も確認していなければ空のままにしてください。" |
| `curate.label_availability` | the label of the choice of whether the source can be had | "Whether the source can be had" | "出典を入手できるか" |
| `curate.availability_hint` | under that choice | "As the person who checked says. Nothing checks it for you." | "確認した人が判断します。自動では確認されません。" |
| `curate.confirm` | the box that judges the sources and the status again on the wording the claim has now | "Judge the sources and the status again on the wording the claim has now" | "出典と扱いを、主張の現在の文面について改めて判断する" |
| `curate.confirm_hint` | under that box | "Use this when the claim was reworded and you have read its sources against the new wording." | "主張の文面が変わり、出典を新しい文面と照らして読んだときに使ってください。" |
| `curate.submit` | the button that sends the curation proposal for review | "Send for review" | "レビューに送る" |
| `curate.nothing` | a problem: the form differs from what the wiki has in nothing | "Nothing in the form differs from what the wiki has now. Change something first." | "フォームの内容は、Wiki の現在の内容と変わりません。先に何かを変更してください。" |
| `touch.heading` | the heading of the list of claims a proposal touches | "Claims this change touches" | "この変更が触れる主張" |
| `touch.intro` | under that heading | "These claims are said in paragraphs this change rewords or removes. The wiki shows what it can see; it does not say whether a reworded paragraph still means the same." | "これらの主張は、この変更で文面が変わる、または削除される段落に書かれています。Wiki は見えることだけを示し、文面が変わった段落が同じ意味かどうかは判断しません。" |
| `touch.reworded` | a line of that list; `{words}` is how the paragraph reads after the change | "The paragraph “{words}” is reworded. It stays the same claim, because its marker stays." | "段落「{words}」の文面が変わります。目印が残るため、同じ主張のままです。" |
| `touch.removed` | a line of that list; `{words}` is how the paragraph read before | "The paragraph “{words}” is removed. The claim is no longer said there." | "段落「{words}」が削除されます。この主張はそこには書かれなくなります。" |
| `touch.links_earlier` | under such a line: sources that were judged on the wording the paragraph had; `{count}` is how many | "{count} source was judged on the earlier wording. It will be shown as judged on an earlier wording." / "{count} sources were judged on the earlier wording. They will be shown as judged on an earlier wording." | "{count} 件の出典は以前の文言に基づいて判断されています。以前の文言に基づいて判断されたものとして表示されます。" |
| `touch.standing_earlier` | under such a line: the community status was decided on the earlier wording; `{status}` is the status | "Its community status ({status}) was decided on the earlier wording. It will be shown as judged on an earlier wording." | "コミュニティでの扱い（{status}）は以前の文言に基づいて決められています。以前の文言に基づいて判断されたものとして表示されます。" |
| `touch.nothing_earlier` | under such a line: nothing was judged on the earlier wording | "Nothing was judged on the earlier wording." | "以前の文言に基づいて判断されたものはありません。" |
| `touch.reconfirm_hint` | above the button that proposes judging those claims again, on an accepted proposal | "One proposal for all of them: it judges their sources, and their status where one was decided, on the wording they have now. It changes no page, and someone has to accept it." | "すべてをまとめて一つの提案にします。出典と、決められている場合はコミュニティでの扱いを、いまの文面について改めて判断します。ページは変更せず、受け入れる人が必要です。" |
| `touch.reconfirm_button` | the button that proposes judging those claims again | "Propose judging them again" | "改めて判断する提案をする" |
| `touch.reconfirm_later` | on a proposal that is not accepted yet, under that list | "Once this proposal is accepted, a person can propose judging these claims again here, in one step." | "この提案が受け入れられたら、ここから一度の操作で、これらの主張を改めて判断する提案ができます。" |
| `touch.reconfirm_summary` | the summary of the proposal that judges the claims again; `{summary}` is the summary of the proposal that reworded them | "Judge the claims again after: {summary}" | "{summary} の後に主張を改めて判断する" |
| `touch.nothing_to_judge` | a note: every claim of the list is judged on the wording it has now | "Nothing needs judging again: each of these claims is judged on the wording it has now." | "改めて判断する必要はありません。これらの主張はどれも、いまの文面について判断されています。" |
| `touch.reconfirm_open` | a note in place of the reconfirm step: a proposal made to judge the claims again is still open (the placeholder links to it) | "Judging these claims again is already proposed: {proposal}. That proposal is still open." | "これらの主張を改めて判断する提案はすでにあります: {proposal}。その提案はまだ開いています。" |
| `touch.reconfirm_done` | a note in place of the reconfirm step: an accepted proposal judged every claim of the list again | "Each of these claims was judged again on the wording it has now, by a proposal that was accepted." | "これらの主張はどれも、受け入れられた提案で、いまの文面について改めて判断されています。" |
| `touch.reconfirm_of` | a note on a curation proposal made by the reconfirm step: the change it re-confirms; `{proposal}` links the proposal that made that change | "This proposal judges again the claims that the change made by {proposal} left judged on an earlier wording." | "この提案は、{proposal} による変更で以前の文言に基づいて判断されたままになった主張を、改めて判断します。" |
| `invalid.knowledge_not_shown` | when a proposal's claim or source file changes something its page would not describe line by line | "A change to a claim or a source in this proposal is one this page would not describe, so nobody reviewing it could see what it does. It is not sent." | "この提案の主張または出典の変更には、このページが説明しないものがあり、確認する人が内容を見られません。送信できません。" |
| `invalid.knowledge_unjudged` | when a proposal adds or changes a source link judged on a wording the claim does not have once the proposal is made | "A source link this proposal adds to a claim or changes is judged on a wording that no paragraph of that claim has once the proposal is made. It is not sent." | "この提案が主張に追加または変更する出典との結びつきは、提案を反映した後のその主張のどの段落にもない文言で判断されています。送信できません。" |
| `invalid.knowledge_status_unjudged` | when a proposal sets or changes a claim's community status judged on a wording the claim does not have once the proposal is made | "The community status this proposal sets on a claim is judged on a wording that no paragraph of that claim has once the proposal is made. It is not sent." | "この提案が主張に設定するコミュニティでの扱いは、提案を反映した後のその主張のどの段落にもない文言で判断されています。送信できません。" |
| `know.change_rejudged` | a line of a proposal: what a status or a source was judged on is now this wording; `{subject}` is the next two rows, `{words}` the wording | "What {subject} was judged on becomes this wording: “{words}”" | "{subject} を判断したときの文面が、次の文面に変わります: 「{words}」" |
| `know.change_rejudged_unseen` | the same, when no paragraph of the claim has that wording once the proposal is made | "What {subject} was judged on becomes a wording that none of the claim's paragraphs has once this proposal is made." | "{subject} を判断したときの文面が、この提案のあとには主張のどの段落にもない文面に変わります。" |
| `know.change_rejudged_cleared` | the same, when it is no longer tied to a wording | "It is no longer recorded which wording {subject} was judged on." | "{subject} を判断した文面は、記録されなくなります。" |
| `know.rejudged_status` | the subject of those lines: the claim's status | "its community status" | "コミュニティでの扱い" |
| `know.rejudged_source` | the subject of those lines: a source the claim cites; `{source}` is its name, set apart | "the source {source} that it cites" | "引用している出典 {source}" |
| `know.nothing_changes` | a note on a proposal page whose claim and source files are the files the wiki already has | "The claim and source files in this proposal are the files the wiki already has: they change nothing." | "この提案の主張・出典ファイルは、Wiki にすでにあるファイルと同じです。変更はありません。" |
| `attach.direction` | a problem: a text of the source holds a character that changes the direction of text or is not shown | "A text in the source holds a character that changes the direction of text or is not shown, which cannot be kept." | "出典の文章に、文字の向きを変える文字や、表示されない文字が含まれていて、保存できません。" |
| `know.replaced_unreadable_claim` | a line of a proposal: a claim file the wiki has and cannot read is replaced or removed; `{id}` is its identifier | "Replaces or removes a claim file that cannot be read ({id}). What it held is not known." | "読み取れない主張ファイル（{id}）を置き換えるか削除します。その内容は分かりません。" |
| `know.replaced_unreadable_source` | the same, for a source file | "Replaces or removes a source file that cannot be read ({id}). What it held is not known." | "読み取れない出典ファイル（{id}）を置き換えるか削除します。その内容は分かりません。" |
| `know.made_lifecycle` | under a recorded claim | "Where it stands in its life: {lifecycle}." | "主張の段階: {lifecycle}。" |
| `know.made_related` | under a recorded claim; `{other}` is the other claim, named as in `know.claim_made` | "It has a relation to the claim {other}: {relation}." | "主張 {other} との関係があります: {relation}。" |
| `know.source_made_availability` | under a recorded source | "Whether it can be had: {availability}." | "入手できるかどうか: {availability}。" |
| `know.source_where` | under a recorded source; `{form}` is how the reference is written, `{reference}` the reference | "Where it is found ({form}): {reference}." | "参照先: {reference}（{form}）。" |
| `know.source_copy` | under a recorded source | "A copy of it is kept." | "写しが保存されています。" |
| `know.source_change_unsuperseded` | under a changed source | "It is no longer marked as replaced." | "置き換えられたという印がなくなります。" |
| `know.source_change_reference_cleared` | under a changed source | "It no longer says where it is found." | "参照先が書かれなくなります。" |
| `know.source_nameless` | the name of a source that has no title, author or date in the wiki or the proposal, in a line of that list (its identifier follows it, see `know.subject_source_id`) | "A source without a title, author or date" | "タイトルも著者も日付もない出典" |
| `know.subject_claim` | the name of a claim in a line of that list when no paragraph it is said in can be found; `{id}` is its whole identifier, in `<code>`, linked to the claim's page when the wiki has the claim | "{id}" | "{id}" |
| `know.subject_claim_id` | the name of a claim in a line of that list: `{excerpt}` is the beginning of a paragraph it is said in, `{id}` its **whole** identifier, in `<code>`, linked to the claim's page when the wiki has the claim (identifiers are written by whoever writes the file, so a shortened form could be copied; two claims can be said in one paragraph, and two paragraphs can begin alike, so the words alone do not tell which claim a line is about) | "“{excerpt}” [claim {id}]" | "「{excerpt}」［主張 {id}］" |
| `know.subject_source_id` | the name of a source in a line of that list: `{name}` is its name (title, author, date), set apart, `{id}` its **whole** identifier, in `<code>`, linked to the source's line on the page of the claim the line is about when there is one (two sources can have the same name, and a shortened identifier could be copied) | "{name} [source {id}]" | "{name}［出典 {id}］" |
| `know.subject_words` | the name of a paragraph in a line of that list when its page cannot be named, or the paragraph cannot be found (then `{words}` is its marker, `^` and the block's id); `{words}` is otherwise an excerpt of its words, set apart | "“{words}”" | "「{words}」" |
| `know.subject_paragraph` | the name of a paragraph in a line of that list: `{words}` is an excerpt of its words (the first 80 characters), set apart, `{page}` the title of the page it is on, as the proposal leaves it, set apart | "“{words}” on the page {page}" | "ページ {page} の「{words}」" |
| `know.subject_paragraph_block` | the same, when another paragraph of that page begins with the same words (a claim that moves between them would read as no change); `{block}` is the marker of the block, in `<code>` | "“{words}” (the paragraph marked {block}) on the page {page}" | "ページ {page} の「{words}」（段落の印 {block}）" |
| `know.removed_had_standing` | under a removed claim: what is lost with it; `{standing}` is the community status it had | "Its community status goes with it: {standing}." | "コミュニティでの扱いも一緒に削除されます: {standing}。" |
| `know.removed_had_link` | under a removed claim, one line for each source it cited; `{source}` is the source's name, set apart, `{relation}` and `{bearing}` how it spoke to the claim | "Its link to the source {source} goes with it: it {relation} the claim {bearing}." | "出典 {source} との結びつきも一緒に削除されます: {relation}（{bearing}）。" |
| `know.removed_had_reviewed` | under a removed source that was marked as checked; `{day}` is the day | "The day it was last checked goes with it: {day}." | "最後に確認した日も一緒に削除されます: {day}。" |
| `know.removed_had_availability` | under a removed source; `{availability}` is what was recorded of whether it can be had | "What is recorded of whether it can be had goes with it: {availability}." | "入手できるかどうかの記録も一緒に削除されます: {availability}。" |
| `health.sources_name` | the name of the list of sources a person should look at again | "Sources to review" | "見直す出典" |
| `health.sources_desc` | what that list shows | "Sources that were last reviewed long ago or never, and sources a person marked as unavailable, each with the claims that cite it. The wiki checks nothing and fetches nothing: a person looks at the source and says so in a proposal." | "ずいぶん前に確認されたきり、または一度も確認されていない出典と、確認した人が入手できないと記した出典を、それを引用する主張とともに示します。Wiki は何も確認せず、何も取得しません。人が出典を確かめ、提案でそのことを記します。" |
| `health.col_source` | the heading of the column with a source's name | "Source" | "出典" |
| `health.col_why` | the heading of the column that says why a source is listed | "Why it is listed" | "挙げられている理由" |
| `health.col_claims` | the heading of the column with the claims that cite a source | "Claims that cite it" | "それを引用する主張" |
| `health.sources_action` | in each row of that list: what would resolve it | "Look at the source, then propose the day you looked and whether it can be had." | "出典を確かめたうえで、確かめた日と、入手できるかどうかを提案してください。" |
| `health.none_sources` | in place of that list when there is no source to list | "No source needs a look." | "見直す必要のある出典はありません。" |
| `health.sources_unavailable` | a reason in that list: a person who checked marked the source as unavailable | "A person who checked marked it as unavailable." | "確認した人が、入手できないと記しています。" |
| `health.sources_never` | a reason in that list: no one has recorded looking at the source | "No one has recorded looking at it." | "確認したと記録した人はまだいません。" |
| `health.sources_last` | under a source in that list that is listed for another reason; `{day}` is the day it was last reviewed, as written | "Last reviewed on {day}." | "最後の確認は {day} です。" |
| `health.sources_overdue` | a reason in that list; `{day}` is the day it was last reviewed, as written, `{limit}` the number of days after which a review is old | "Last reviewed on {day}, more than {limit} days ago." | "最後の確認は {day} です（{limit} 日を超えて経過しています）。" |
| `health.sources_claims` | in the cell of the claims that cite a source; `{count}` is how many | "{count} claim cites it:" / "{count} claims cite it:" | "{count} 件の主張がこれを引用しています:" |
| `health.sources_cut` | after that sentence when more claims cite the source than are named; `{limit}` is how many are named | "The first {limit} are named." | "先頭の {limit} 件だけを挙げています。" |
| `health.sources_no_claims` | in the cell of the claims when no claim cites the source | "No claim cites it." | "これを引用する主張はありません。" |
| `health.sources_claim` | the name of a claim that cites a source; `{where}` is the page it is said on, `{how}` how the source bears on it | "{where} ({how})" | "{where}（{how}）" |
| `health.sources_claim_id` | the name of a claim that cites a source, where a page says it: the page, then the claim's whole identifier in `<code>`; `{where}` is the page it is said on, `{id}` the identifier | "{where} [claim {id}]" | "{where}［主張 {id}］" |
| `health.sources_claim_nowhere` | the name of a claim that cites a source and that no page says now; `{id}` is its identifier | "A claim said on no page now, identifier {id}" | "いまどのページにも書かれていない主張、識別子 {id}" |
| `health.sources_setting` | under that list; `{days}` is the number of days after which a review is old | "A source is listed when it was last reviewed more than {days} days ago. The person who runs this server sets the number." | "最後の確認から {days} 日を超えた出典が挙げられます。この日数は、このサーバーの管理者が定めます。" |
| `health.sources_future` | a reason in that list: the source's file says a person reviewed it on a day that has not come (a mistyped year, for one); `{day}` is that day, as written | "Recorded as reviewed on {day}, a day that has not come." | "確認した日として {day} と記録されていますが、その日はまだ来ていません。" |
| `health.sources_showing` | under that list when it has more rows than a page; `{from}` and `{to}` are the places of the first and the last row shown, `{total}` how many rows the list has | "Showing sources {from} to {to} of {total}." | "{total} 件のうち {from} 件目から {to} 件目までを表示しています。" |
| `health.sources_more` | the link to the next rows of that list | "Show the next sources" | "続きの出典を表示" |
| `health.sources_first` | the link back to the first rows of that list, on a later page of it | "Show the first sources" | "最初の出典を表示" |
| `health.sources_no_more` | the whole of that list's body when the page asked for begins after its last row (the list is shorter than when the link was made) | "No more sources." | "これ以上の出典はありません。" |
| `know.curate_link` | the link to the curation form, beside a claim (on its page, in a row of that list, under a refusal that says the change needs a curation proposal), for those who may propose | "Propose a change to its status or sources" | "この主張の扱いや出典の変更を提案する" |
| `know.curate_link_of` | the same link where a page that is not the claim's offers it (a proposal's page, a refusal), one claim or several; `{claim}` is the claim's whole identifier, in `<code>` | "Propose a change to the status or sources of the claim {claim}" | "主張 {claim} の扱いや出典の変更を提案する" |
| `know.curate_more` | under those links when a change touches more claims than are offered a form; `{count}` is how many more | "{count} more claim is touched: its own page leads to its curation form." / "{count} more claims are touched: each claim's own page leads to its curation form." | "ほかに {count} 件の主張にも関わります。それぞれの主張のページから、扱いや出典の変更を提案できます。" |
| `claim_thread.heading` | the heading of a claim's discussion on the claim's page | "Discussion of this claim" | "この主張についての議論" |
| `claim_thread.never_changes` | under that heading, in one sentence: what a discussion does not do | "A discussion never changes a claim: only a proposal that people accept does." | "議論が主張を変えることはありません。主張を変えるのは、人々が受け入れた提案だけです。" |
| `claim_thread.total` | under that sentence when the discussion has comments; `{count}` is how many in all | "{count} comment" / "{count} comments" | "{count} 件のコメント" |
| `claim_thread.none` | in place of the comments when nobody has written in the discussion | "Nobody has discussed this claim yet." | "この主張についての議論はまだありません。" |
| `claim_thread.meta` | the line of a comment in a claim's discussion; `{number}` is its place in the discussion, `{when}` the time | "Comment {number} · {when}" | "コメント {number} · {when}" |
| `claim_thread.in_reply_to` | under a comment that answers another; `{number}` is the place of the comment it answers | "In reply to comment {number}." | "コメント {number} への返信です。" |
| `claim_thread.more` | the link to the next comments, under a long discussion | "Show the next comments" | "続きのコメントを表示" |
| `claim_thread.first` | the link back to the first comments, on a later page of a long discussion | "Show the first comments" | "最初のコメントを表示" |
| `claim_thread.unavailable` | in place of the discussion when its records cannot be read just now | "The discussion of this claim could not be read now." | "この主張の議論を現在は読み取れません。" |
| `claim_thread.form_label` | the label of the field that adds a comment to a claim's discussion | "Add a comment to this discussion" | "この議論にコメントを追加" |
| `claim_thread.form_reply` | above that field when the comment answers another; `{number}` is the place of the comment it answers | "Replying to comment {number}" | "コメント {number} への返信" |
| `claim_thread.back` | the way back to the claim's page from a refused comment | "Back to the claim" | "主張のページに戻る" |
| `api.claim_lost` | a problem of the write API: the text leaves out a paragraph that claims are said in and `drops` does not name it with its page; `{path}` is the page's path, `{block}` the paragraph's marker, `{excerpt}` how it begins | "The paragraph marked ^{block} on {path}, which begins “{excerpt}”, is where claims are said, and this change leaves it out. To remove it, name it in `drops` with the `path` {path} and the `marker` {block}. To keep it, put it back." | "{path} の、「{excerpt}」で始まるマーカー ^{block} の段落は主張が書かれている場所ですが、この変更ではその段落がなくなります。削除するときは `drops` に `path` として {path}、`marker` として {block} を指定してください。残すときは元に戻してください。" |
| `api.drop_unused` | a problem of the write API: `drops` names a paragraph of a page that the change does not leave out of it, or that no claim is said in; `{path}` is the page's path, `{block}` the paragraph's marker | "`drops` names the paragraph marked ^{block} on {path}, but this change does not leave it out of that page, or no claim is said in it. Name only the paragraphs this change removes." | "`drops` に {path} のマーカー ^{block} の段落が指定されていますが、この変更ではその段落は {path} から削除されないか、その段落に書かれた主張がありません。この変更で削除する段落だけを指定してください。" |
| `api.base_hidden` | a problem of the write API (`unacceptable`, reason `base-hidden`): the text the proposal is based on (a page or a knowledge file at its base) is hidden by moderation, so the proposal cannot be written against it | "The text this proposal is based on is hidden by moderation, so nothing can be written against it. Base the proposal on the wiki's current version." | "この提案の元になっている本文はモデレーションにより非表示のため、それを土台に書くことはできません。Wiki の現在の版を元にして提案してください。" |
| `claim_thread.in_reply_to_link` | under a comment that answers another, when the comment it answers can be linked to; `{comment}` is a link to it, worded by `claim_thread.comment_label` | "In reply to {comment}." | "{comment} への返信です。" |
| `claim_thread.comment_label` | the words of that link; `{number}` is the place of the comment in its thread | "comment {number}" | "コメント {number}" |
| `curate.label_remove` | the label of the box in the curation form that lets a link go | "The claim no longer cites this source" | "この主張はこの出典を引用しなくなる" |
| `curate.remove_hint` | under that box | "Ticking this removes the link between the claim and the source. The source's own record stays, and other claims keep their links to it." | "この欄にチェックを入れると、主張と出典との結びつきが外れます。出典自体の記録は残り、ほかの主張の結びつきもそのままです。" |
| `curate.work_hint` | above the fields of a source in the curation form | "Who and what this source is, where it is found and which source replaces it are corrected here. A new place to find it ends the check of the old one: the day it was last checked and whether it can be had, above, stay as they are, are not carried to the new place and are refused if you change them, and the new place has no check until you give the day you checked it, below. A change of white space alone in where it is found keeps the check. A field shows a text without its line breaks, so a change of line breaks alone cannot be made here: make it through the API." | "この出典が何であるか、どこで見つかるか、どの出典に置き換えられるかは、ここで訂正します。見つかる場所を変えると、古い場所の確認は終わります。上の、最後に確認した日と入手できるかどうかは、そのままにしておく必要があり（変えると受け付けられません）、新しい場所に引き継がれず、下に新しい場所を確認した日を書くまで、新しい場所の確認はありません。見つかる場所の空白だけの変更では、確認は残ります。入力欄には改行が取り除かれて表示されるため、改行だけの変更はここではできません。API で行ってください。" |
| `curate.label_superseded` | the label of the field for the source that replaces this one | "The source that replaces it" | "これを置き換える出典" |
| `curate.superseded_hint` | under that field | "The identifier of another source in this wiki. Leave it empty if no source replaces it." | "この Wiki にある別の出典の識別子です。置き換える出典がなければ空のままにしてください。" |
| `curate.removed_and_changed` | a problem: a link is both changed and removed in the curation form | "A link is either changed or removed, not both. Untick the box, or leave the link as it was." | "結びつきは変更するか外すかのどちらかです。両方はできません。チェックを外すか、結びつきを元のままにしてください。" |
| `curate.replaced_by_itself` | a problem: a source is named as replacing itself | "A source cannot be replaced by itself." | "出典を、その出典自身に置き換えることはできません。" |
| `curate.unknown_successor` | a problem: the source that replaces another is not a source of the wiki, or is not written as an identifier | "The source that replaces this one has to be a source in this wiki, written as its identifier." | "置き換える出典は、この Wiki にある出典で、識別子の形で書く必要があります。" |
| `curate.successor_cycle` | a problem: the sources named as replacing one another come back to a source already named | "The sources that replace one another must not come back to one already named. Name a source that does not lead back to this one." | "置き換えの連なりが、すでに挙げた出典に戻ってはいけません。この出典に戻らない出典を指定してください。" |
| `know.not_by_form` | on a proposal page, a refused send and a refused revision, instead of the sentence that says a change needs a curation proposal when the change only removes a claim or a source file, and beside it when the change also has what a curation proposal makes (each said once: K67); it says what is done instead of removing: the claim or the source is retired (RFC 006 D-10; it replaced *not offered in this version*) | "Removing a claim or a source file is not offered. To stop relying on one, retire it with a curation proposal, and say why." | "主張や出典のファイルを削除する操作は提供していません。頼らないようにするには、キュレーション提案で、理由を添えて役目を終えたことにしてください。" |
| `know.source_spacing_title` | a line under a changed source on a proposal's page, when only the white space of its title changes; `{was}` and `{now}` are the two spellings with every space, tab and line break marked, and a mark, a `[` or a `]` the text itself holds written by its code point | "Only the white space in its title changes (␣ is a space, ⇥ a tab, ↵ a line break, [U+XXXX] a character by its code point: other white space, and any of these marks, a [ or a ] that the text itself holds): {was} becomes {now}." | "タイトルの空白だけが変わります（␣ は空白、⇥ はタブ、↵ は改行、[U+XXXX] は文字をコードポイントで示したもので、そのほかの空白と、元の文字列にある上記の記号や [ と ] を表します）: {was} が {now} になります。" |
| `know.source_spacing_author` | the same, for the author or publisher | "Only the white space in its author or publisher changes (␣ is a space, ⇥ a tab, ↵ a line break, [U+XXXX] a character by its code point: other white space, and any of these marks, a [ or a ] that the text itself holds): {was} becomes {now}." | "著者または発行者の空白だけが変わります（␣ は空白、⇥ はタブ、↵ は改行、[U+XXXX] は文字をコードポイントで示したもので、そのほかの空白と、元の文字列にある上記の記号や [ と ] を表します）: {was} が {now} になります。" |
| `know.source_spacing_date` | the same, for the date | "Only the white space in its date changes (␣ is a space, ⇥ a tab, ↵ a line break, [U+XXXX] a character by its code point: other white space, and any of these marks, a [ or a ] that the text itself holds): {was} becomes {now}." | "日付の空白だけが変わります（␣ は空白、⇥ はタブ、↵ は改行、[U+XXXX] は文字をコードポイントで示したもので、そのほかの空白と、元の文字列にある上記の記号や [ と ] を表します）: {was} が {now} になります。" |
| `know.source_spacing_reference` | the same, for where the source is found | "Only the white space in where it is found changes (␣ is a space, ⇥ a tab, ↵ a line break, [U+XXXX] a character by its code point: other white space, and any of these marks, a [ or a ] that the text itself holds): {was} becomes {now}." | "参照先の空白だけが変わります（␣ は空白、⇥ はタブ、↵ は改行、[U+XXXX] は文字をコードポイントで示したもので、そのほかの空白と、元の文字列にある上記の記号や [ と ] を表します）: {was} が {now} になります。" |
| `know.source_spacing_none` | in the white-space line, a spelling that is nothing (the part had none, or has none now) | "(none)" | "（なし）" |
| `know.source_review_stays` | a line under a changed source on a proposal's page, when its title, author, date or reference changes and the day it was checked stays | "The review of {day} stays: accept only if this is still the same work." | "{day} の確認はそのまま残ります。同じ資料のままである場合にだけ受け入れてください。" |
| `know.source_cited_by` | a line after the one above, once for each claim that cites the source (as the view's tip has it) and that the proposal does not change; `{claim}` names the claim | "A claim that cites it, and that this proposal does not change: {claim}" | "この出典を引用していて、この提案では変更されない主張: {claim}" |
| `know.source_cited_by_more` | after those lines when there are more than are listed; `{count}` is how many more | "{count} more claim that cites it is not listed." / "{count} more claims that cite it are not listed." | "この出典を引用しているほかの主張 {count} 件は一覧に含まれていません。" |
| `curate.successor_cycle_at` | a problem on the curation form: the sources that replace one another come back to one already named, said for the source whose chain returns; `{title}` is that source's title as the form's legend gives it and `{id}` its whole id in `<code>`, which tells apart two sources of one title | "Source: {title} ({id}). The sources that replace one another must not come back to one already named. Name a source for "The source that replaces it" that does not lead back to this one." | "出典: {title}（{id}）。置き換えの連なりが、すでに挙げた出典に戻ってはいけません。「これを置き換える出典」には、この出典に戻らない出典を指定してください。" |
| `invalid.knowledge_check_unstated` | when a proposal moves a source to another reference and the source carries a day it was last checked or an answer on whether it can be had that the proposal does not state (a day that does not name the proposal itself, or an answer with no such day); it names the way to state a check: `checked` in a curation, the proposal's own id in `last_reviewed.proposal` in files written by hand | "A source in this proposal is found somewhere else than it is now, and carries a day it was last checked, or whether it can be had, that this proposal does not state. A check of the new place is stated by the proposal and never taken from the old one: in a curation, with `checked` (the day and the answer for the new reference); in files written by hand, with a day that names this proposal's own id in `last_reviewed.proposal`. It is not sent." | "この提案にある出典は、いまとは別の場所で見つかることになっているのに、この提案が示していない、最後に確認した日または入手できるかどうかを持っています。新しい場所を確認したことは、古い場所のものから引き継がず、提案の中で示してください。キュレーションでは `checked`（新しい参照先の日と答え）で、手で書いたファイルでは `last_reviewed.proposal` にこの提案自身の ID を書いた日で示します。送信できません。" |
| `curate.label_checked_day` | the label of the field for the day a person checked a source's new reference, in the curation form | "The day you checked the new reference (year-month-day)" | "新しい参照先を確認した日（年-月-日）" |
| `curate.checked_day_hint` | under that field | "Only with a new place to find it, above. The day you looked at the new place. It cannot be earlier than the day the old place was last checked, or a day that has not come. It is never taken from the day above." | "見つかる場所を上で変えたときだけ使います。新しい場所を実際に見た日を書きます。古い場所を最後に確認した日より前の日や、まだ来ていない日にはできません。上の日から引き継がれることはありません。" |
| `curate.label_checked_availability` | the label of the choice of whether a source can be had at its new reference | "Whether it can be had at the new reference" | "新しい参照先で入手できるか" |
| `curate.checked_availability_hint` | under that choice | "As the person who looked at the new place says. It needs the day you checked it, above." | "新しい場所を見た人が判断します。上の、確認した日が必要です。" |
| `curate.check_no_day` | a problem on the curation form: an answer about the new reference is given without the day it was checked; `{title}` is the source's title as the form's legend gives it and `{id}` its whole id in `<code>`, which tells apart two sources of one title | "Source: {title} ({id}). An answer about the new reference needs the day you checked it. Give the day, or leave the answer as not known." | "出典: {title}（{id}）。新しい参照先について答えるには、確認した日が必要です。日を書くか、答えを「不明」のままにしてください。" |
| `curate.check_not_a_day` | a problem on the curation form: the day the new reference was checked is not written year, month, day; `{title}` is the source's title as the form's legend gives it and `{id}` its whole id in `<code>`, which tells apart two sources of one title | "Source: {title} ({id}). The day you checked the new reference has to be written year, month, day, like 2026-11-04." | "出典: {title}（{id}）。新しい参照先を確認した日は、2026-11-04 のように年、月、日の順で書いてください。" |
| `curate.check_before_review` | a problem on the curation form: the day the new reference was checked is earlier than the day the old one was last checked; `{day}` is that day; `{title}` is the source's title as the form's legend gives it and `{id}` its whole id in `<code>`, which tells apart two sources of one title | "Source: {title} ({id}). The day you checked the new reference cannot be earlier than {day}, the day the old reference was last checked." | "出典: {title}（{id}）。新しい参照先を確認した日は、古い参照先を最後に確認した日（{day}）より前にはできません。" |
| `curate.check_no_new_reference` | a problem on the curation form: a day for a new reference is given and where the source is found is not changed; `{title}` is the source's title as the form's legend gives it and `{id}` its whole id in `<code>`, which tells apart two sources of one title | "Source: {title} ({id}). The day you checked the new reference goes with a change of where the source is found; a change of white space alone does not move the reference. Change where it is found, or leave the day and the answer empty." | "出典: {title}（{id}）。新しい参照先を確認した日は、出典の見つかる場所を変えるときのものです。空白だけの違いは、場所を変えたことになりません。場所を変えるか、日と答えを空にしてください。" |
| `know.check_unstated` | on a proposal that moves a source to another reference and the source carries a day it was last checked or an answer on whether it can be had that the proposal does not state, with the way to state a check as above (a draft may hold one; the submission refuses it); also, under *Not signed: a claim or source file is not acceptable*, the sentence for the same refusal at acceptance | "A source in this proposal is found somewhere else than it was at the base of the proposal, and carries a day it was last checked, or whether it can be had, that this proposal does not state. A check of the new place is stated by the proposal and never taken from the old one: in a curation, with `checked` (the day and the answer for the new reference); in files written by hand, with a day that names this proposal's own id in `last_reviewed.proposal`. It cannot be accepted as it is." | "この提案にある出典は、提案の基にした時点とは別の場所で見つかることになっているのに、この提案が示していない、最後に確認した日または入手できるかどうかを持っています。新しい場所を確認したことは、古い場所のものから引き継がず、提案の中で示してください。キュレーションでは `checked`（新しい参照先の日と答え）で、手で書いたファイルでは `last_reviewed.proposal` にこの提案自身の ID を書いた日で示します。このままでは受け入れられません。" |
| `outcome_note.knowledge_kept` | under that outcome, after the sentence of each rule the change broke, when none of them was about the form of a file | "Nothing was changed, and the proposal is still held for review." | "何も変更しておらず、提案はレビュー待ちで保持されたままです。" |
| `curate.check_old_day` | a problem on the curation form: where the source is found is changed and the day it was last checked, which is for the old place, is changed in the same proposal (the move clears it, so it must stay as the base has it); `{title}` is the source's title as the form's legend gives it and `{id}` its whole id in `<code>`, which tells apart two sources of one title | "Source: {title} ({id}). Where it is found is changed, and that clears the day it was last checked, which is for the old place. Leave that day as the base of the proposal has it (put it back if you cleared or changed it), and give the day you checked the new place in the field for the new reference." | "出典: {title}（{id}）。見つかる場所を変えると、古い場所について最後に確認した日は消えます。その日は、提案の基にした時点のままにしてください（空にしたり変えたりした場合は元に戻してください）。新しい場所を確認した日は、新しい参照先の欄に書いてください。" |
| `curate.check_old_answer` | the same for whether the source can be had, which is for the old place | "Source: {title} ({id}). Where it is found is changed, and that clears whether it can be had, which is for the old place. Leave that answer as the base of the proposal has it (put it back if you changed it), and give what you found at the new place in the field for the new reference." | "出典: {title}（{id}）。見つかる場所を変えると、古い場所について入手できるかどうかは消えます。その答えは、提案の基にした時点のままにしてください（変えた場合は元に戻してください）。新しい場所で分かったことは、新しい参照先の欄に書いてください。" |
| `know.check_before_review` | under *Not signed: a claim or source file is not acceptable*, for a source moved to another reference whose stated check names a day earlier than the day the old reference was last checked, when a reviewer accepts a proposal that no curation form made | "A source in this proposal is found somewhere else than it was at the base of the proposal, and the day the proposal states for the check of the new place is earlier than the day the old place was last checked. It cannot be accepted as it is." | "この提案にある出典は、提案の基にした時点とは別の場所で見つかることになっていて、提案が示す新しい場所を確認した日は、古い場所を最後に確認した日より前になっています。このままでは受け入れられません。" |
| `know.check_not_come` | the same for a stated check whose day has not come yet in any timezone | "A source in this proposal is found somewhere else than it was at the base of the proposal, and the day the proposal states for the check of the new place has not come yet in any timezone. It cannot be accepted as it is." | "この提案にある出典は、提案の基にした時点とは別の場所で見つかることになっていて、提案が示す新しい場所を確認した日は、世界のどのタイムゾーンでもまだ来ていない日になっています。このままでは受け入れられません。" |
| `outcome.governance_invalid` | the outcome of an acceptance refused before signing because a change to the rules of the wiki is not acceptable; nothing was changed | "Not signed: a change to the rules of this wiki is not acceptable" | "署名されませんでした: この Wiki のルールの変更を受け付けられません" |
| `outcome_note.governance_invalid` | under that outcome, after the line that names each file and the rule it breaks | "Nothing was changed, and the proposal is still held for review. Correct the file and accept again." | "何も変更しておらず、提案はレビュー待ちで保持されたままです。ファイルを直してから、もう一度受け入れてください。" |
| `governance.fault_line` | the line that names the file of the rules of the wiki, the line in it and the rule it breaks (never what the file says) | "{file}, line {line}: {rule}" | "{file} の {line} 行目: {rule}" |
| `governance.fault_file` | the same, for a rule that is about the whole file or a change that is not about a line | "{file}: {rule}" | "{file}: {rule}" |
| `governance.rule_not_text` | the rule a file of the rules of the wiki breaks: it is not text | "The file is not text." | "ファイルが文章ではありません。" |
| `governance.rule_too_long` | the same: it is longer than the rules of a wiki may be | "The file is longer than the rules of a wiki may be." | "ファイルが、Wiki のルールとして許される長さを超えています。" |
| `governance.rule_wrong_shape` | the same: it is not in the form the rules are written in, or a value is not of the kind its key needs | "The file is not in the form the rules of a wiki are written in, or a value is not of the kind its key needs." | "ファイルが、Wiki のルールの書き方になっていないか、値がその項目に合った種類ではありません。" |
| `governance.rule_unknown_key` | the same: a key the rules of a wiki do not have | "The file has a key that the rules of a wiki do not have." | "Wiki のルールにはない項目が書かれています。" |
| `governance.rule_repeated_key` | the same: a key written twice | "A key is written twice." | "同じ項目が 2 回書かれています。" |
| `governance.rule_unknown_value` | the same: a value that is not one of the words its key allows | "A value is not one of the words its key allows." | "値が、その項目で使える言葉のどれでもありません。" |
| `governance.rule_out_of_range` | the same: a number outside the range its key allows | "A number is outside the range its key allows." | "数がその項目で使える範囲の外にあります。" |
| `governance.rule_bounds` | the same: a list or a text that is too long | "A list or a text is longer than the rules of a wiki allow." | "一覧または文章が、Wiki のルールで許される長さを超えています。" |
| `governance.rule_forbidden_character` | the same: a control character, a direction mark or a line separator | "The file has a control character, a direction mark or a line separator, which the rules of a wiki do not allow." | "ファイルに、制御文字、文字の向きを変える記号、または行の区切り文字があります。Wiki のルールでは使えません。" |
| `governance.rule_missing_key` | the same: a key the rules need is missing, or a text is empty | "A key the rules of a wiki need is missing, or a text is empty." | "Wiki のルールに必要な項目がないか、文章が空です。" |
| `governance.rule_duplicate` | the same: the same page or the same title with its pages below is protected twice | "The same page, or the same title with the pages below it, is protected twice." | "同じページ、または同じタイトルとその下にあるページが、2 回保護されています。" |
| `governance.rule_ordering_propose_above_review` | the same: the ordering rule is broken, proposing above reviewing | "The order of the roles is broken: the role that may propose is above the role that may review." | "役割の順序が崩れています。提案できる役割が、レビューできる役割より上になっています。" |
| `governance.rule_ordering_review_above_accept` | the same: the ordering rule is broken, reviewing above accepting | "The order of the roles is broken: the role that may review is above the role that may accept." | "役割の順序が崩れています。レビューできる役割が、受け入れられる役割より上になっています。" |
| `governance.rule_ordering_moderate_below_reviewer` | the same: the ordering rule is broken, moderating below the reviewer | "The order of the roles is broken: the role that may moderate is below reviewer." | "役割の順序が崩れています。モデレーションを行える役割が、レビュアーより下になっています。" |
| `governance.rule_ordering_decide_appeal_below_moderate` | the same: the ordering rule is broken, deciding appeals below moderating | "The order of the roles is broken: the role that decides appeals is below the role that may moderate, so it could not reverse what a moderator did." | "役割の順序が崩れています。申し立てを決定する役割が、モデレーションを行える役割より下になっているため、モデレーターの行ったことを取り消せません。" |
| `governance.rule_platform_limit_entry_max` | the same: the role every signed-in account holds is above what the operator allows | "The role every signed-in account holds is above the highest the person who runs this server allows." | "サインインしているすべてのアカウントが持つ役割が、このサーバーの管理者が許す上限を超えています。" |
| `governance.rule_platform_limit_limit_days` | the same: a period is longer than the operator allows | "A period is longer than the longest the person who runs this server allows." | "期間が、このサーバーの管理者が許す最長の期間を超えています。" |
| `governance.rule_outside_default_view` | the same: a proposal in a view that is not the default one changes the rules of the wiki | "The rules of a wiki are changed in the default view only, and this proposal is in another view." | "Wiki のルールを変更できるのは既定のビューだけで、この提案はほかのビューにあります。" |
| `governance.rule_unknown_file` | the same: a path under governance/ that is none of the three files | "Under governance/ there are exactly three files, constitution.yaml, policy.yaml and interwiki.yaml, and this change is to another." | "governance/ にあるのは constitution.yaml、policy.yaml、interwiki.yaml の 3 つのファイルだけで、この変更は別のファイルについてです。" |
| `governance.rule_not_a_file` | the same: where one of the three files belongs the repository has something that is not an ordinary file (a directory, a link), so the wiki refuses every write | "Where this file belongs there is something that is not an ordinary file." | "このファイルがあるべき場所に、通常のファイルではないものがあります。" |
| `governance.rule_prefix_is_namespace` | the same: a prefix of the interwiki map is how the titles of some pages of the wiki begin, so a link with it could mean two things | "A prefix of the interwiki map is how the titles of some pages of this wiki begin (such as Help/ or Help:), so a link with it could mean two things." | "Wiki 間リンクの対応表の接頭辞が、この Wiki の一部のページのタイトルの先頭（Help/ や Help: など）と同じです。その接頭辞を使ったリンクは、2 通りの意味に取れてしまいます。" |
| `governance.rule_template_not_https` | the same: an address template of the interwiki map is not an https address | "An address template of the interwiki map is not an https address." | "Wiki 間リンクの対応表のアドレスのテンプレートが、https で始まるアドレスになっていません。" |
| `governance.rule_template_host` | the same: an address template has no host name, or one that is not a host name | "An address template of the interwiki map has no host name, or one that is not a host name." | "Wiki 間リンクの対応表のアドレスのテンプレートに、ホスト名がないか、ホスト名ではないものがあります。" |
| `governance.rule_template_userinfo` | the same: an address template names a user (user@host) | "An address template of the interwiki map names a user (user@host), which a link may not carry." | "Wiki 間リンクの対応表のアドレスのテンプレートに、ユーザー名（user@host）があります。リンクには含められません。" |
| `governance.rule_template_placeholder` | the same: an address template does not have the page title's place exactly once, in the path or the query, or has another curly bracket | "An address template of the interwiki map must hold the page title exactly once, written as the word title between curly brackets, in the path or the query, and no other curly bracket." | "Wiki 間リンクの対応表のアドレスのテンプレートには、ページのタイトルを入れる場所を、パスまたはクエリの中に 1 つだけ（title という語を波括弧で囲んで）書く必要があります。ほかの波括弧は使えません。" |
| `governance.rule_template_character` | the same: an address template has a space, a character outside ASCII or one of a few symbols a web address is not written with here | "An address template of the interwiki map has a character that is not allowed in it: a space, a character outside ASCII, a quotation mark, an angle bracket, a backslash, a caret, a backtick or a vertical bar." | "Wiki 間リンクの対応表のアドレスのテンプレートに、使えない文字があります。空白、ASCII 以外の文字、引用符、山括弧、バックスラッシュ、キャレット、バッククォート、縦線のいずれかです。" |
| `outcome.governance_rung` | the outcome of an acceptance refused because the rules of the wiki ask a higher role to accept a change to them | "Not signed: this change to the rules of this wiki needs a higher role" | "署名されませんでした: この Wiki のルールの変更には、より上の役割が必要です" |
| `outcome_note.governance_rung_maintainer` | under that outcome, when the rules ask for a maintainer | "The rules of this wiki say that a change to them is accepted by a maintainer or an admin of the wiki. Nothing was changed, and the proposal is still held for review." | "この Wiki のルールでは、ルールの変更を受け入れられるのは、この Wiki のメンテナーまたは管理者です。何も変更しておらず、提案はレビュー待ちで保持されたままです。" |
| `outcome_note.governance_rung_admin` | under that outcome, when the rules ask for an admin (always, for the constitution) | "The rules of this wiki say that a change to them is accepted by an admin of the wiki. Nothing was changed, and the proposal is still held for review." | "この Wiki のルールでは、ルールの変更を受け入れられるのは、この Wiki の管理者です。何も変更しておらず、提案はレビュー待ちで保持されたままです。" |
| `outcome.approvals_missing` | the outcome of an acceptance refused because the latest revision has fewer approvals than the rules of the wiki ask for | "Not signed: it needs more approvals" | "署名されませんでした: 承認がまだ足りません" |
| `outcome_note.approvals_missing` | under that outcome: how many approvals the rules ask for and how many the latest revision has (counted by the number asked for) | "The rules of this wiki ask for {count} approval of the latest revision from someone other than the proposer who can review, and it has {have}. Nothing was changed, and the proposal is still held for review." / "The rules of this wiki ask for {count} approvals of the latest revision from people other than the proposer who can review, and it has {have}. Nothing was changed, and the proposal is still held for review." | "この Wiki のルールでは、提案者以外でレビューできる人からの、最新の修正版への承認が {count} 件必要です。現在は {have} 件です。何も変更しておらず、提案はレビュー待ちで保持されたままです。" |
| `outcome_note.author_restricted` | under the outcome *not allowed*, when the proposal replaces or takes away a knowledge file the wiki cannot read and its author, who is not the person accepting, is restricted: only the moderating rung proposes that, and a restriction holds the author below it (the restriction's reason and end are the author's alone, so they are not said) | "This proposal replaces or takes away a knowledge file the wiki cannot read, which only someone who may moderate this wiki can propose, and its author is restricted for now. Nothing was changed, and the proposal is still held for review." | "この提案は、この Wiki が読めない知識ファイルを置き換える、または取り除くものです。それを提案できるのはこの Wiki でモデレーションを行える役割を持つ人だけですが、提案者はいま制限を受けています。何も変更しておらず、提案はレビュー待ちで保持されたままです。" |
| `outcome_note.author_not_allowed` | the same, when the author no longer holds the rung that moderates for any other reason (a role taken away or lowered, a rule that asks more) | "This proposal replaces or takes away a knowledge file the wiki cannot read, which only someone who may moderate this wiki can propose, and its author no longer may. Nothing was changed, and the proposal is still held for review." | "この提案は、この Wiki が読めない知識ファイルを置き換える、または取り除くものです。それを提案できるのはこの Wiki でモデレーションを行える役割を持つ人だけですが、提案者はもうその役割を持っていません。何も変更しておらず、提案はレビュー待ちで保持されたままです。" |
| `outcome.rules_unreadable` | the outcome of a change refused because a file of the rules of the wiki cannot be read: every change is refused until it is repaired | "Not changed: the rules of this wiki cannot be read" | "変更できませんでした: この Wiki のルールを読めません" |
| `outcome_note.rules_unreadable` | under that outcome, after the line that names the file and the rule it breaks | "Nothing in this wiki can be changed until the rules are repaired. It can still be read. An admin of the wiki can propose a change that repairs only the rules, and accept it." | "ルールが直るまで、この Wiki では何も変更できません。読むことはできます。この Wiki の管理者は、ルールだけを直す変更を提案して、受け入れることができます。" |
| `outcome_note.rules_unreadable_found` | under that outcome, when the file cannot be read because something that is not an ordinary file stands where it belongs: what stands there (at most 50 names, then *and N more*), and what repairs it | "These stand where the file belongs: {list}. An admin of the wiki repairs the rules by proposing a change that removes these and writes the file." | "このファイルがあるべき場所に、次のものがあります: {list}。この Wiki の管理者が、これらを削除してファイルを書く変更を提案すると、ルールを直せます。" |
| `governance.found_more` | after the names it lists, how many more there were | "and {more} more" | "ほか {more} 件" |
| `invalid.governance_path` | the refusal of a proposal that writes a path under governance/ that is not one of the three files, or renames one | "Under governance/ a proposal may write constitution.yaml, policy.yaml and interwiki.yaml and nothing else, and cannot rename them." | "governance/ の下に書けるのは constitution.yaml、policy.yaml、interwiki.yaml だけで、名前を変えることもできません。" |
| `invalid.governance_mixed` | the refusal of a proposal that changes a governance file and also changes a page or anything else: a change to the rules is proposed on its own | "A change to the rules of this wiki is proposed on its own: a proposal that changes constitution.yaml, policy.yaml or interwiki.yaml cannot change a page or anything else." | "この Wiki のルールの変更は、それだけで提案します。constitution.yaml、policy.yaml、interwiki.yaml を変更する提案では、ページなどほかのものを変更できません。" |
| `invalid.attachment_write` | the refusal of a proposal that writes a file under attachments/ (a proposal only removes one; RFC 011 D-6; N-7) | "Files cannot be added or changed by a proposal yet. A proposal can only remove a file." | "ファイルの追加や変更は、まだ提案ではできません。提案でできるのはファイルの削除だけです。" |
| `invalid.attachment_sidecar_alone` | the refusal of a proposal that removes a file's license note (its sidecar) and not the file (N-7) | "A file's license information can only be removed together with the file." | "ファイルのライセンス情報は、そのファイルと一緒でなければ削除できません。" |
| `invalid.attachment_sidecar_left` | the refusal of a proposal that removes a file that has a license note without the note (N-7) | "This file has license information that the proposal does not remove. A file is removed together with its license information." | "このファイルにはライセンス情報がありますが、この提案ではそれを削除していません。ファイルはライセンス情報と一緒に削除する必要があります。" |
| `invalid.attachment_not_there` | the refusal of a proposal that removes a file the wiki did not have where the proposal was written (N-7) | "This file was not in the wiki when the proposal was written, so there is nothing to remove." | "提案が書かれた時点で、このファイルは Wiki にありませんでした。削除するものはありません。" |
| `invalid.attachment_name` | the refusal of a proposal that removes a path under attachments/ that is not the name a file may have (N-7) | "This is not the name of a file in this wiki, so it cannot be removed." | "これはこの Wiki にあるファイルの名前ではないため、削除できません。" |
| `invalid.attachment_on_too_many_pages` | the refusal of the acceptance of a file's removal, and the note on the pages that show such a removal, when {limit} or more pages show or link to the file (the link graph's bound, so too many to check their protections; S-2); `{limit}` is the bound, read from the program's own constant | "This file is shown or linked on {limit} or more pages. That is too many to check their protections, so its removal cannot be accepted." | "このファイルは {limit} 件以上のページで表示またはリンクされています。それらのページの保護を確認しきれないため、このファイルの削除は受け入れられません。" |
| `invalid.namespace_mapped` | the refusal of a new page, or of the place a page is moved to, whose title begins with a prefix of the interwiki map (a link with that prefix leads to another site, so the page could not be reached by its own title): it names the prefix and the host it leads to | "{prefix} is a prefix of this wiki's interwiki map and leads to {host}. A page whose title begins with it (as {prefix}/ or {prefix}:) could not be reached by its own title, so choose another title." | "{prefix} は、この Wiki の Wiki 間リンクの対応表で {host} につながる接頭辞です。この接頭辞で始まるタイトルのページは、そのタイトルでは開けなくなるため、別のタイトルにしてください。" |
| `proposal.approvals_unreachable` | the warning on a proposal's page when the rules ask for more approvals than the people who could give them (counted by the number asked for) | "The rules of this wiki ask for {count} approval from someone other than the proposer, and not enough people can give it yet. No proposal can be accepted until more people hold the role that reviews." / "The rules of this wiki ask for {count} approvals from people other than the proposer, and not enough people can give them yet. No proposal can be accepted until more people hold the role that reviews." | "この Wiki のルールでは、提案者以外の人からの承認が {count} 件必要ですが、承認できる人がまだ足りません。レビューできる役割を持つ人が増えるまで、どの提案も受け入れられません。" |
| `protection.heading` | the heading of the protections shown on a page, on a proposal form and on a proposal's page | "Protections" | "保護" |
| `protection.note` | under that heading, once: who may still propose and what a protection is for | "Anyone who may propose can still propose a change. A protection says what it takes to accept one." | "提案できる人は、これまでどおり変更を提案できます。保護は、変更を受け入れるために何が必要かを定めています。" |
| `protection.kind_standing` | the kind of a protection that is part of the rules of the wiki | "By this wiki's rules" | "この Wiki のルールによる保護" |
| `protection.kind_temporary` | the kind of a protection that someone put in place for a time; `{until}` is when it ends | "Temporarily, until {until}" | "{until} までの一時的な保護" |
| `protection.on_page` | what a protection is on, when it is on one page; `{title}` is the page | "On the page {title}." | "ページ {title} が対象です。" |
| `protection.on_namespace` | what a protection is on, when it is on the pages below a title; `{title}` is the title | "On the pages under {title}/ (not the page {title})." | "{title}/ の下にあるページが対象です（ページ {title} 自体は含みません）。" |
| `protection.requires_review` | what a protection asks: an approval first | "A change here is accepted only after someone other than the proposer has approved it." | "ここへの変更は、提案者以外の人が承認した後でなければ受け入れられません。" |
| `protection.requires_rung` | what a protection asks: a role; `{role}` is the role | "A change here is accepted only by {role} or a higher role." | "ここへの変更を受け入れられるのは、{role} の役割か、それより上の役割の人だけです。" |
| `protection.reason` | the reason of a protection, as its author wrote it; `{reason}` is the text | "Reason: {reason}" | "理由: {reason}" |
| `outcome.protected` | the outcome of an acceptance held back by a protection of a page the change touches | "Not signed: a protection holds it" | "署名されませんでした: 保護により保留されています" |
| `outcome_note.protected_rung` | under that outcome, when the protection asks a higher role; `{role}` is the role | "A protection on a page this change touches says it is accepted only by {role} or a higher role. Nothing was changed, and the proposal is still held for review." | "この変更が触れるページの保護により、受け入れられるのは {role} の役割か、それより上の役割の人だけです。何も変更しておらず、提案はレビュー待ちで保持されたままです。" |
| `outcome_note.protected_review` | under that outcome, when the protection asks for an approval first | "A protection on a page this change touches asks first for an approval from someone other than the proposer. Nothing was changed, and the proposal is still held for review." | "この変更が触れるページの保護により、先に提案者以外の人の承認が必要です。何も変更しておらず、提案はレビュー待ちで保持されたままです。" |
| `title.protect` | the title of the page that puts a protection in place | "Protect a page · {wiki} · {product}" | "ページを保護 · {wiki} · {product}" |
| `protect.link` | the link on a page, offered to those who may moderate | "Protect this page" | "このページを保護する" |
| `protect.heading` | the heading of that page | "Protect a page" | "ページを保護する" |
| `protect.intro` | the first paragraph of that page | "A protection asks more of whoever accepts a change to the page. It ends by itself on the day you set, and everyone who can read the page sees it with its reason. A protection that is part of the rules of this wiki is changed by proposing a change to the rules." | "保護は、ページへの変更を受け入れる人に、より多くを求めます。設定した日に自動で終了し、そのページを読める人全員に理由とともに表示されます。この Wiki のルールの一部である保護は、ルールの変更を提案して変更します。" |
| `protect.target_legend` | the legend of the choice of what to protect | "What to protect" | "保護の対象" |
| `protect.target_page` | the choice to protect one page | "This page only" | "このページだけ" |
| `protect.target_namespace` | the choice to protect the pages below a title, not the page of that title | "Every page below this title, and not the page itself" | "このタイトルの下にあるすべてのページ（このタイトルのページ自体は含みません）" |
| `protect.title_label` | the label of the field for the title | "Title" | "タイトル" |
| `protect.require_legend` | the legend of the choice of what the protection asks | "What it asks" | "求めること" |
| `protect.require_review` | the choice to ask for an approval first | "An approval first: someone other than the proposer approves before a change is accepted" | "先に承認を求める: 変更を受け入れる前に、提案者以外の人が承認する" |
| `protect.require_rung` | the choice to ask for a role | "A role: only this role or a higher one accepts a change" | "役割を求める: この役割か、それより上の役割の人だけが変更を受け入れる" |
| `protect.rung_label` | the label of the choice of the role | "Role" | "役割" |
| `protect.reason_label` | the label of the reason's field | "Reason, shown to everyone who reads the page" | "理由（このページを読む人全員に表示されます）" |
| `protect.days_label` | the label of the field for how long; `{limit}` is the most days | "Days it lasts, at most {limit}" | "期間（日数。最長 {limit} 日）" |
| `protect.in_force` | above the form when a temporary protection is in force on the target | "A temporary protection is in force here. Renewing replaces what it asks, its reason and its end. Lifting ends it now." | "一時的な保護がすでに有効です。更新すると、求めること、理由、終了日が置き換わります。解除すると、すぐに終了します。" |
| `protect.set` | the button that puts a protection in place | "Protect" | "保護する" |
| `protect.renew` | the button that renews it | "Renew" | "更新する" |
| `protect.lift` | the button that lifts it | "Lift the protection" | "保護を解除する" |
| `protect.problem_title` | a problem: the title is not one a page or a namespace has | "Give a title as the wiki writes it, with no slash at either end." | "タイトルは、Wiki での書き方のとおりに、前後にスラッシュを付けずに入力してください。" |
| `protect.problem_require` | a problem: what the protection asks was not chosen | "Choose what the protection asks." | "保護で求めることを選んでください。" |
| `protect.problem_rung` | a problem: the role was not chosen | "Choose a role." | "役割を選んでください。" |
| `protect.problem_reason` | a problem: the reason is empty or is not one line; `{limit}` is the most characters | "Give a reason of one line, at most {limit} characters." | "理由は 1 行で、{limit} 文字までで入力してください。" |
| `protect.problem_days` | a problem: the days are not a number of days; `{limit}` is the most | "Give a whole number of days from 1 to {limit}." | "日数は、1 から {limit} までの整数で入力してください。" |
| `protect.problem_too_long` | a problem: the days are above what the platform allows; `{limit}` is the most days | "A protection lasts at most {limit} days. The person who runs this server sets that limit (INKLKUNN_GOVERNANCE_LIMIT_DAYS)." | "保護の期間は {limit} 日までです。この上限は、このサーバーの管理者が設定しています（INKLKUNN_GOVERNANCE_LIMIT_DAYS）。" |
| `protect.problem_in_force` | a problem: a temporary protection is there already | "A temporary protection is in force here already. Renew it or lift it." | "一時的な保護がすでに有効です。更新するか、解除してください。" |
| `protect.problem_not_in_force` | a problem: there is no temporary protection to renew or lift | "No temporary protection is in force here, so there is nothing to renew or lift." | "有効な一時的な保護がないため、更新も解除もできません。" |
| `protect.problem_changed` | a problem on the form that renews or lifts a temporary protection: someone else renewed or lifted it first, so nothing was recorded | "It changed while you acted. Look again." | "操作している間に状態が変わりました。もう一度確認してください。" |
| `people.changed` | the sentence of the refusal of a change of a rung or of a restriction when the record changed under the act (someone renewed or lifted the same restriction first): nothing was recorded | "It changed while you acted. Look again." | "操作している間に状態が変わりました。もう一度確認してください。" |
| `protect.not_allowed` | under the outcome not allowed, on that page | "Only people who hold the role that moderates in this wiki can protect a page. Nothing was changed." | "この Wiki でモデレーションを行える役割を持つ人だけが、ページを保護できます。何も変更していません。" |
| `protect.not_kept` | the page when this server keeps no temporary protections | "This server does not keep temporary protections, so nothing was changed." | "このサーバーは一時的な保護を保存しないため、何も変更していません。" |
| `protect.unavailable` | the page when the records could not be used | "The protection could not be recorded just now. Nothing was changed. Try again in a little while; if it keeps happening, tell the person who runs this server." | "保護を記録できませんでした。何も変更していません。しばらくしてからもう一度お試しください。何度も起きる場合は、このサーバーの管理者にお知らせください。" |
| `protect.back` | the link back to the page that was being protected | "Back to the page" | "ページに戻る" |
| `role.observer` | the name of the role that reads and follows what happens, wherever a role is named | "observer" | "閲覧者" |
| `role.questioner` | the name of the role that asks and comments | "questioner" | "質問者" |
| `role.contributor` | the name of the role that proposes changes | "contributor" | "コントリビューター" |
| `role.reviewer` | the name of the role that reviews proposals and creates views | "reviewer" | "レビュアー" |
| `role.maintainer` | the name of the role that accepts proposals and moderates | "maintainer" | "メンテナー" |
| `role.admin` | the name of the role that looks after the wiki | "admin" | "管理者" |
| `restriction.notice` | to a restricted person: on the page of every act the restriction refuses, on the people page and on the account page; the first of three sentences | "You are restricted in this wiki: you can read it, and you cannot comment, propose or review until the restriction ends." | "この Wiki では制限を受けています。読むことはできますが、制限が終わるまで、コメント、提案、レビューはできません。" |
| `restriction.reason` | the second sentence: the reason the restricted person was given (also, to people who can restrict, beside each restricted person on the people page) | "The reason given: {reason}" | "示された理由: {reason}" |
| `restriction.until` | the third sentence: when the restriction ends; from that moment it no longer applies | "The restriction ends on {date}." | "制限は {date} に終わります。" |
| `restriction.nothing_changed` | after the three sentences, on the page of an act that a restriction refused | "Nothing was changed." | "何も変更していません。" |
| `title.people` | the title of the people page | "People · {wiki} · {product}" | "人と役割 · {wiki} · {product}" |
| `people.heading` | the heading of the people page | "People and roles" | "人と役割" |
| `people.intro` | under the heading of the people page | "A role says what a person may do in this wiki. These are the roles, lowest first, and the people who hold each one." | "役割は、この Wiki で人ができることを決めます。ここには、役割が低い順に、それぞれの役割を持つ人を示しています。" |
| `people.roles_heading` | the heading over the list of roles | "Roles" | "役割" |
| `people.entry_none` | on the people page of a wiki whose rules give no role to a person who signs in | "A person who signs in holds no role in this wiki until someone grants them one: they can read it, and nothing more." | "サインインした人は、だれかが役割を付与するまで、この Wiki での役割を持ちません。読むことはできますが、それ以上のことはできません。" |
| `people.entry_given` | on the people page of a wiki whose rules give every person who signs in a role without a grant | "Every person who signs in holds the role {role} in this wiki without being granted it." | "サインインしたすべての人は、付与されなくても、この Wiki で {role} の役割を持ちます。" |
| `people.entry_none_restricted` | on the people page of a wiki that only people who were granted a role can read | "Only people who were granted a role in this wiki can read it or take part." | "この Wiki の役割を付与された人だけが、読んだり参加したりできます。" |
| `people.entry_no_effect` | on the people page of a wiki that only people who were granted a role can read, whose rules give a role to everyone who signs in: it has no effect there | "The rules of this wiki give every person who signs in the role {role}, but that has no effect here: only people who were granted a role in this wiki can read it or take part." | "この Wiki のルールではサインインしたすべての人に {role} の役割が与えられますが、この Wiki では効力がありません。この Wiki の役割を付与された人だけが、読んだり参加したりできます。" |
| `people.promotion_note` | on the people page, after what everyone who signs in holds: nothing promotes a person by itself | "Nothing here promotes anyone by itself: people decide, and no count or score turns into a role." | "ここでは何も自動的に昇格しません。決めるのは人であり、件数や点数が役割になることはありません。" |
| `people.names_note` | on the people page, to a visitor who is not signed in: who is named | "You are not signed in, so you see who holds the reviewer, maintainer and admin roles, and only how many people hold each of the others." | "サインインしていないため、レビュアー、メンテナー、管理者の役割を持つ人の名前は表示されますが、ほかの役割については人数だけが表示されます。" |
| `people.you_heading` | the heading of the part of the people page that says the visitor's own role | "Your role" | "あなたの役割" |
| `people.you_grant` | on the people page and the account page: the role a person holds because someone granted it | "You hold the role {role} in this wiki, because it was granted to you." | "あなたはこの Wiki で {role} の役割を持っています。この役割は付与されたものです。" |
| `people.you_entry` | on the people page and the account page: the role a person holds because the wiki gives it to everyone who signs in | "You hold the role {role} in this wiki, because the wiki gives it to everyone who signs in." | "あなたはこの Wiki で {role} の役割を持っています。この Wiki では、サインインしたすべての人にこの役割が与えられます。" |
| `people.you_none` | on the people page and the account page: a person who holds no role in the wiki | "You hold no role in this wiki: you can read it, and nothing more." | "あなたはこの Wiki で役割を持っていません。読むことはできますが、それ以上のことはできません。" |
| `people.grant_link` | on the people page, for a person who may give roles: the way to the form | "Set a person's role" | "人の役割を設定する" |
| `people.restrict_link` | on the people page, for a person who may restrict: the way to the form | "Restrict a person" | "人を制限する" |
| `people.promotion` | under a role on the people page and beside it on the form: what the rules of the wiki say it looks for before granting the role ({text} is the wiki's own sentence) | "What this wiki looks for before it grants this role: {text}" | "この Wiki がこの役割を付与する前に見ること: {text}" |
| `people.no_one` | under a role on the people page when no one holds it | "No one holds this role yet." | "この役割を持つ人はまだいません。" |
| `people.holder_count` | under a role on the people page, to a visitor who is not signed in: only how many hold it (counted by the number) | "{count} person holds this role." / "{count} people hold this role." | "この役割を持つ人は {count} 人です。" |
| `people.is_you` | beside a person's name on the people page when it is the visitor | "{person} (you)" | "{person}（あなた）" |
| `people.restricted_mark` | beside a person's name on the people page, to people who may restrict: the person is restricted | "{person}, restricted until {date}" | "{person}、{date} まで制限中" |
| `people.change_link_of` | beside a person on the people page: the way to the form that sets their role | "Set the role of {person}" | "{person} の役割を設定する" |
| `people.restrict_link_of` | beside a person on the people page: the way to the form that restricts them | "Restrict {person}" | "{person} を制限する" |
| `people.renew_link_of` | beside a restricted person on the people page: the way to the form that renews the restriction | "Renew the restriction of {person}" | "{person} の制限を更新する" |
| `people.lift_link_of` | beside a restricted person on the people page: the way to the form that lifts the restriction | "Lift the restriction of {person}" | "{person} の制限を解除する" |
| `people.restricted_heading` | the heading of the list of restricted people, on the people page, to people who may restrict | "Restricted people" | "制限されている人" |
| `people.restricted_intro` | under that heading | "These people can read this wiki and cannot comment, propose or review until the date shown. Only people who can restrict, and the person restricted, see a restriction." | "ここに挙げた人は、示された日まで、この Wiki を読むことはできますが、コメント、提案、レビューはできません。制限を見られるのは、制限する権限を持つ人と、制限された本人だけです。" |
| `people.restricted_none` | in that list when no one is restricted | "No one is restricted." | "制限されている人はいません。" |
| `people.restricted_row` | one restricted person in that list, with the reason beside it | "{person}, until {date}." | "{person}、{date} まで。" |
| `people.done_granted` | on the people page after a role was set | "The role was set." | "役割を設定しました。" |
| `people.done_revoked` | on the people page after a role was taken away | "The role was taken away." | "役割を取り消しました。" |
| `people.done_restricted` | on the people page after a person was restricted | "The person was restricted." | "制限しました。" |
| `people.done_renewed` | on the people page after a restriction was renewed | "The restriction was renewed." | "制限を更新しました。" |
| `people.done_lifted` | on the people page after a restriction was lifted | "The restriction was lifted." | "制限を解除しました。" |
| `people.back` | the way back from a form of the people pages | "Back to the people of this wiki" | "この Wiki の人と役割に戻る" |
| `about.people_link` | on the about page: the way to the people page | "People and roles of this wiki" | "この Wiki の人と役割" |
| `title.people_grant` | the title of the form that sets a role | "Set a role · {wiki} · {product}" | "役割を設定 · {wiki} · {product}" |
| `title.people_restrict` | the title of the form that restricts a person | "Restrict a person · {wiki} · {product}" | "人を制限 · {wiki} · {product}" |
| `title.people_renew` | the title of the form that renews a restriction | "Renew a restriction · {wiki} · {product}" | "制限を更新 · {wiki} · {product}" |
| `title.people_lift` | the title of the form that lifts a restriction | "Lift a restriction · {wiki} · {product}" | "制限を解除 · {wiki} · {product}" |
| `people_grant.heading` | the heading of the form that sets a role | "Set a role" | "役割を設定する" |
| `people_grant.intro` | under that heading | "Give a person a role in this wiki, switch the role they hold to another, or take it away. Your name and your role are recorded with what you do." | "この Wiki での人の役割を付与し、別の役割に切り替え、または取り消します。この操作には、あなたの名前と役割が記録されます。" |
| `people_grant.submit` | the button of the form that sets a role | "Set the role" | "役割を設定する" |
| `people_grant.role_legend` | the legend of the roles to choose from | "The role" | "役割" |
| `people_grant.reach` | under that legend: the highest role the person may give | "You can give roles up to {role}." | "あなたが付与できる役割は、{role} までです。" |
| `people_grant.none` | the last choice of the roles: taking the person's role away | "No role (take the role away)" | "役割なし（役割を取り消す）" |
| `people_restrict.heading` | the heading of the form that restricts a person | "Restrict a person" | "人を制限する" |
| `people_restrict.intro` | under that heading | "A restricted person can read this wiki and cannot comment, propose or review until the restriction ends. They are told the reason and the end date." | "制限された人は、制限が終わるまで、この Wiki を読むことはできますが、コメント、提案、レビューはできません。理由と終了日は本人に伝えられます。" |
| `people_restrict.submit` | the button of the form that restricts a person | "Restrict" | "制限する" |
| `people_renew.heading` | the heading of the form that renews a restriction | "Renew a restriction" | "制限を更新する" |
| `people_renew.intro` | under that heading | "Renewing sets a new reason and a new end date, counted from now." | "更新すると、新しい理由と、今から数えた新しい終了日が設定されます。" |
| `people_renew.submit` | the button of the form that renews a restriction | "Renew the restriction" | "制限を更新する" |
| `people_lift.heading` | the heading of the form that lifts a restriction | "Lift a restriction" | "制限を解除する" |
| `people_lift.intro` | under that heading | "Lifting a restriction ends it now. The person can comment, propose and review again." | "制限を解除すると、制限はすぐに終わります。その人は、またコメント、提案、レビューができるようになります。" |
| `people_lift.submit` | the button of the form that lifts a restriction | "Lift the restriction" | "制限を解除する" |
| `people.who_label` | the label of the field that names the person, on the forms of the people pages | "The person" | "対象の人" |
| `people.who_hint` | under that field | "Their sign-in name or their account id." | "サインイン名か、アカウント ID。" |
| `people.days_label` | the label of the number of days a restriction lasts | "For how many days" | "何日間" |
| `people.days_hint` | under that field: the longest a restriction may last | "From 1 to {limit} days: the most the person who runs this server allows." | "1 日から {limit} 日まで。このサーバーの管理者が許す最長の期間です。" |
| `people.reason_label` | the label of the optional reason | "Why (optional)" | "理由（任意）" |
| `people.reason_label_required` | the label of the reason of a restriction, which the person is told | "The reason the person is told" | "本人に伝える理由" |
| `people.reason_hint` | under the reason | "One line, at most {limit} characters." | "1 行で、{limit} 文字までです。" |
| `people.problem_role_missing` | a problem of the form that sets a role: none was chosen | "Choose a role, or choose to take the role away." | "役割を選ぶか、役割を取り消すことを選んでください。" |
| `people.problem_no_account` | a problem of the forms of the people pages: no account has that sign-in name or id | "There is no account with that sign-in name or id." | "そのサインイン名または ID のアカウントはありません。" |
| `people.problem_own_role` | a problem of the form that sets a role: it is the person's own | "Nobody sets their own role." | "自分の役割は、自分では設定できません。" |
| `people.problem_nothing_changes` | a problem of the form that sets a role: the person already holds it | "This person already holds that role." | "その人はすでにその役割を持っています。" |
| `people.problem_above_reach` | a problem of the form that sets a role, for a maintainer: the role they hold or the role they would give is above what the rules let a maintainer give | "The rules of this wiki let a maintainer give and take away roles only up to {role}, and this goes above that." | "この Wiki のルールでは、メンテナーが付与したり取り消したりできる役割は {role} までです。この操作はそれを超えています。" |
| `people.problem_last_admin` | a problem of the form that sets a role: the person is the last admin who can sign in | "This is the last admin of this wiki who can sign in, so their role is not taken away or lowered. Give the admin role to someone else first." | "この人は、サインインできるこの Wiki 最後の管理者です。役割を取り消したり下げたりはできません。先にほかの人に管理者の役割を付与してください。" |
| `people.problem_own_restriction` | a problem of the forms that restrict, renew or lift: it is the person's own | "Nobody acts on their own restriction." | "自分自身の制限は操作できません。" |
| `people.problem_admin` | a problem of the form that restricts: the person is an admin | "Nobody restricts an admin of a wiki." | "Wiki の管理者は制限できません。" |
| `people.problem_not_below` | a problem of the forms that restrict, renew or lift: the person holds a role that is not below the doer's | "You can restrict only a person whose role is below your own." | "制限できるのは、自分より下の役割の人だけです。" |
| `people.problem_not_restricted` | a problem of the forms that renew or lift: the person is not restricted | "This person is not restricted." | "この人は制限されていません。" |
| `people.problem_already_restricted` | a problem of the form that restricts: the person is restricted already | "This person is restricted until {date} already. Renew the restriction to change it." | "この人は、すでに {date} まで制限されています。変更するには、制限を更新してください。" |
| `people.problem_days` | a problem of the forms that restrict or renew: the number of days is not from 1 to the operator's limit | "A restriction lasts from 1 day to {limit} days." | "制限の期間は、1 日から {limit} 日までです。" |
| `people.problem_reason_missing` | a problem of the forms that restrict or renew: no reason | "Write the reason: the person is told it." | "理由を書いてください。本人に伝えられます。" |
| `people.problem_reason_long` | a problem of the forms of the people pages: the reason is too long | "The reason is longer than {limit} characters." | "理由が {limit} 文字を超えています。" |
| `people.problem_reason_lines` | a problem of the forms of the people pages: the reason is not one line | "Write the reason on one line." | "理由は 1 行で書いてください。" |
| `account.wikis_heading` | the heading of the part of the account page that says the person's role in each wiki | "Your role in each wiki" | "各 Wiki でのあなたの役割" |
| `account.wikis_intro` | under that heading | "The role you hold in each wiki you can read, and what gives it to you. A restriction, if there is one, is told here with its reason and its end." | "読める Wiki ごとに、あなたの役割と、その役割の理由を示します。制限がある場合は、理由と終了日もここに示します。" |
| `account.wikis_none` | in that part when there is no wiki the person can read | "There is no wiki you can read here yet." | "いま読める Wiki はありません。" |
| `tombstone.fact` | the line that stands in place of what moderation hid, one for each part: `{part}` is what is hidden, `{category}` why, `{role}` the role that hid it, `{date}` when | "Hidden by moderation: {part}. Reason: {category}. Role: {role}. Date: {date}." | "モデレーションにより非表示: {part}。理由: {category}。役割: {role}。日時: {date}。" |
| `tombstone.removed_fact` | the line that stands in place of what a permanent removal took out, one for each part: `{part}` is what was hidden, `{category}` why, `{hidden}` when it was hidden, `{removed}` when it was removed. No role, no unhide | "Removed for good by the person who runs this server: {part}. Reason: {category}. Date hidden: {hidden}. Date removed: {removed}." | "このサーバーの管理者により完全に削除: {part}。理由: {category}。非表示にした日時: {hidden}。削除した日時: {removed}。" |
| `tombstone.restored_fact` | the line of the moderation log for a restored part: `{part}` is what was restored, `{role}` the role that restored it, `{date}` when | "Restored: {part}. Role: {role}. Date: {date}." | "元に戻しました: {part}。役割: {role}。日時: {date}。" |
| `tombstone.part_content` | the name of the text of a revision or the body of a comment, in a line about what is hidden | "the text" | "本文" |
| `tombstone.part_summary` | the name of the summary of a revision, in a line about what is hidden | "the summary" | "要約" |
| `tombstone.part_author` | the name of the author, in a line about what is hidden | "the author" | "作成者" |
| `tombstone.cat_personal_data` | the reason category of a hiding: personal data | "personal data" | "個人情報" |
| `tombstone.cat_harassment` | the reason category of a hiding: harassment | "harassment" | "嫌がらせ" |
| `tombstone.cat_unlawful` | the reason category of a hiding: unlawful content | "unlawful content" | "違法な内容" |
| `tombstone.cat_copyright` | the reason category of a hiding: copyright | "copyright" | "著作権" |
| `tombstone.cat_spam` | the reason category of a hiding: spam | "spam" | "スパム" |
| `tombstone.cat_other` | the reason category of a hiding: another reason | "another reason" | "その他の理由" |
| `tombstone.author_hidden` | in place of the name of a person whose authorship is hidden | "(hidden)" | "（非表示）" |
| `tombstone.comment_hidden` | in place of a comment whose body is hidden | "This comment is hidden." | "このコメントは非表示です。" |
| `tombstone.diff_from` | on a page of a difference, when the text of the earlier change is hidden | "The text of the earlier change is hidden, so no difference is shown." | "前の変更の本文は非表示のため、差分を表示していません。" |
| `tombstone.diff_to` | on a page of a difference, when the text of the later change is hidden | "The text of the later change is hidden, so no difference is shown." | "後の変更の本文は非表示のため、差分を表示していません。" |
| `tombstone.diff_heading` | the heading of a page of a difference whose text is hidden | "Difference hidden" | "差分は非表示です" |
| `tombstone.at_heading` | the heading of the page of a page as it was after a change, when its text is hidden | "Text hidden" | "本文は非表示です" |
| `tombstone.at_hidden` | on the page of a page as it was after a change, when its text is hidden | "The text of this page after this change is hidden." | "この変更後のページの本文は非表示です。" |
| `tombstone.revision_hidden` | on a proposal's page, in place of the pages of a revision whose text is hidden; `{number}` is the revision | "The text of revision {number} is hidden." | "修正版 {number} の本文は非表示です。" |
| `tombstone.summary_hidden` | in place of the summary of a proposal whose summary is hidden | "(summary hidden)" | "（要約は非表示です）" |
| `tombstone.moderate_link` | the link, offered to those who moderate, to the form that hides or restores | "Hide or restore this" | "非表示にする・元に戻す" |
| `title.moderate` | the title of the page that hides or restores | "Hide or restore · {wiki} · {product}" | "非表示と復元 · {wiki} · {product}" |
| `moderate.heading` | the heading of that page | "Hide or restore" | "非表示にする・元に戻す" |
| `moderate.intro` | the first paragraph of that page | "Hiding keeps the item's place and says why. It does not erase: it can be restored, and no one but the people who moderate sees what is hidden through this site. Moderation here means hiding content, restricting an account for a time, and protecting a page." | "非表示にしても、項目の位置は残り、理由が示されます。消去ではないので、あとで元に戻せます。非表示にした内容は、このサイトでは、モデレーションを行う人以外には表示されません。ここでのモデレーションは、内容の非表示、アカウントの一時的な制限、ページの保護のことです。" |
| `moderate.still_held` | on that page: where the hidden content still is | "What still holds the content: the repository (prikk keeps every object), this server's backups and `archive export`, and any copy made before the hide. Only the person who runs this server can remove it for good, from the command line: that takes it out of the repository and the store, and does not reach a backup, an export or a copy made before the removal, or one outside this server." | "内容が残る場所: リポジトリ（prikk はすべてのオブジェクトを保持します）、このサーバーのバックアップと `archive export`、非表示にする前に作られたコピー。このサーバーの管理者だけが、コマンドラインから内容を完全に削除できます。リポジトリとストアからは消えますが、削除より前に作られたバックアップ、エクスポート、コピー、およびこのサーバーの外にあるコピーには及びません。" |
| `moderate.item_page_revision` | what the form is about, a change in the history; `{id}` is its address | "A change in the history ({id})" | "履歴の変更（{id}）" |
| `moderate.item_proposal_revision` | what the form is about, a revision of a proposal; `{seq}` is the revision, `{id}` the proposal | "Revision {seq} of the proposal {id}" | "提案 {id} の修正版 {seq}" |
| `moderate.item_proposal_comment` | what the form is about, a comment on a proposal; `{id}` is the comment | "A comment on a proposal ({id})" | "提案へのコメント（{id}）" |
| `moderate.item_claim_comment` | what the form is about, a comment in the discussion of a claim; `{id}` is the comment | "A comment in the discussion of a claim ({id})" | "主張についての議論のコメント（{id}）" |
| `moderate.parts_legend` | the legend of the choice of what to hide | "What to hide" | "非表示にするもの" |
| `moderate.label_content` | the choice to hide the text | "The text" | "本文" |
| `moderate.label_summary` | the choice to hide the summary | "The summary" | "要約" |
| `moderate.label_author` | the choice to hide the author | "The author" | "作成者" |
| `moderate.category_legend` | the legend of the choice of why | "Why" | "理由の種類" |
| `moderate.note_label` | the label of the note's field | "Note, shown only to people who moderate" | "メモ（モデレーションを行う人だけに表示されます）" |
| `moderate.hide` | the button that hides | "Hide" | "非表示にする" |
| `moderate.in_force_heading` | the heading of what is hidden now, on that page | "Hidden now" | "いま非表示のもの" |
| `moderate.unhide` | the button that restores what a hiding hid | "Restore" | "元に戻す" |
| `moderate.show` | the button that shows the hidden content | "Show hidden content" | "非表示の内容を表示する" |
| `moderate.show_note` | under that button: showing is recorded | "Showing hidden content is recorded in the audit trail." | "非表示の内容を表示すると、監査の記録に残ります。" |
| `moderate.tip_refused` | on that page, when the text of a change is the current text of a page in a view, so it cannot be hidden; `{view}` is the view | "The text of this change is the current text of a page in the view {view}, and a page's current text is never hidden. First replace or remove it by a proposal, an undo or a new proposal for the page, then hide it here. Its summary and its author can be hidden now." | "この変更の本文は、ビュー {view} のページの現在の本文なので、非表示にできません。ページの現在の本文は、非表示にしないことにしています。先に、提案でこの変更を取り消すか、ページの本文を置き換えるか削除してから、ここで非表示にしてください。要約と作成者は、いま非表示にできます。" |
| `moderate.tip_unchecked` | on that page, when the change cannot be compared with the pages' current text (too large, or a file of it or of a tip could not be read) (Q-5: it says what is true of both causes) | "This change cannot be compared with the current pages, so its text cannot be hidden. Its summary and author can." | "この変更は現在のページと照らし合わせられないため、本文は非表示にできません。要約と作成者は非表示にできます。" |
| `moderate.tip_unresolved` | on that page, when an operation of the change names no file that could be resolved, so the change cannot be compared with the pages' current text | "Some of what this change did could not be traced to a file, so it cannot be compared with the current text of the pages, and its text cannot be hidden. Its summary and its author can be hidden now." | "この変更には、どのファイルに対する操作なのかを特定できなかったものがあり、ページの現在の本文と照らし合わせられないため、本文は非表示にできません。要約と作成者は、いま非表示にできます。" |
| `moderate.tip_link` | the link on that page to the change, where it can be undone by a proposal | "See the change" | "変更を見る" |
| `moderate.declines` | on that page, when hiding the text of a proposal's latest revision also declines the proposal | "Hiding the text of the latest revision of an open proposal also declines the proposal, because a proposal no one can read cannot be reviewed." | "進行中の提案の最新の修正版の本文を非表示にすると、提案も見送られます。だれも読めない提案は、レビューできないからです。" |
| `moderate.survives` | on the form that hides a change's text, when a tip's page still has lines the change added: how many, and that hiding does not hide them | "The current page still contains {count} line this change added. Hiding the change does not hide it; propose an edit that removes it." / "The current page still contains {count} lines this change added. Hiding the change does not hide them; propose an edit that removes them." | "現在のページには、この変更で追加された行がまだ {count} 行あります。この変更を非表示にしても、それらの行は非表示になりません。取り除く編集を提案してください。" |
| `moderate.survives_at_least` | the same, when the count stopped at its bound: at least that many | "The current page still contains at least {count} line this change added. Hiding the change does not hide it; propose an edit that removes it." / "The current page still contains at least {count} lines this change added. Hiding the change does not hide them; propose an edit that removes them." | "現在のページには、この変更で追加された行が少なくとも {count} 行まだあります。この変更を非表示にしても、それらの行は非表示になりません。取り除く編集を提案してください。" |
| `moderate.later_change` | on the form that hides a change, after what still holds the content: a hiding covers this change, not text a later change writes again | "A hiding covers this change. It does not cover text that a later change writes again." | "非表示にできるのはこの変更です。後の変更が同じ文章をもう一度書いた場合、その文章は対象になりません。" |
| `moderate.later_intro` | on the form that hides a change, when later changes of its pages still hold most of the lines it added: a hiding covers this change only, and the people who moderate decide about those | "A hiding covers this change only. These later changes to the page still hold most of the lines it added, and hiding this change does not hide them. Whether to hide them too is for the people who moderate to decide." | "非表示にできるのはこの変更だけです。このページの後の変更のうち、次のものは、この変更が追加した行の大半をまだ含んでいます。この変更を非表示にしても、それらは非表示になりません。それらも非表示にするかどうかは、モデレーションを行う人が決めます。" |
| `moderate.later_item` | one such later change in that list: the page's path, linked to the page as that change left it, and when this server first saw the change | "{path}, first seen {when}" | "{path}（{when} に初めて確認）" |
| `moderate.later_more` | in that list, when more than ten later changes hold the lines: how many are not listed | "and {more} more" | "ほか {more} 件" |
| `moderate.later_hidden` | under that list: later changes whose own text is hidden are not read and not listed | "{count} later change has its own text hidden, so it was not checked and is not listed, whether or not it holds these lines." / "{count} later changes have their own text hidden, so they were not checked and are not listed, whether or not they hold these lines." | "本文が非表示になっている後の変更が {count} 件あります。確認しておらず、これらの行を含んでいるかどうかにかかわらず、一覧にも載せていません。" |
| `moderate.later_unchecked` | under that list: later changes of a page that were not read, because of the bound | "{count} more later change could not be checked: at most {limit} later changes of a page are read, and one too large to compare is skipped." / "{count} more later changes could not be checked: at most {limit} later changes of a page are read, and one too large to compare is skipped." | "後の変更のうち、さらに {count} 件は確認できませんでした。1 つのページで読むのは後の変更の先頭から {limit} 件までで、比べるには大きすぎるものは飛ばします。" |
| `moderate.later_unchecked_at_least` | the same, when the list of later changes itself stopped at its bound: at least that many | "At least {count} more later change could not be checked: at most {limit} later changes of a page are read, and one too large to compare is skipped." / "At least {count} more later changes could not be checked: at most {limit} later changes of a page are read, and one too large to compare is skipped." | "後の変更のうち、さらに少なくとも {count} 件は確認できませんでした。1 つのページで読むのは後の変更の先頭から {limit} 件までで、比べるには大きすぎるものは飛ばします。" |
| `moderate.later_pages_unchecked` | under that list: pages the change wrote that were not looked at, because of the bound | "{count} more page this change wrote could not be checked: at most {limit} pages are looked at, and a page too large to compare is skipped." / "{count} more pages this change wrote could not be checked: at most {limit} pages are looked at, and a page too large to compare is skipped." | "この変更が書いたページのうち、さらに {count} ページは確認できませんでした。見るのは先頭から {limit} ページまでで、比べるには大きすぎるページは飛ばします。" |
| `moderate.later_untraced` | under that list: later changes that may have written the page and that the record cannot say did or did not, so they were not read | "{count} later change may have written this page, but the record of what it did cannot say so either way, so it was not checked and is not listed." / "{count} later changes may have written this page, but the record of what they did cannot say so either way, so they were not checked and are not listed." | "後の変更のうち、{count} 件は、このページを書き換えた可能性がありますが、その変更の記録からは書き換えたかどうか分からないため、確認しておらず、一覧にも載せていません。" |
| `moderate.later_untraced_at_least` | the same, when the list of them stopped at its bound: at least that many | "At least {count} later change may have written this page, but the record of what it did cannot say so either way, so it was not checked and is not listed." / "At least {count} later changes may have written this page, but the record of what they did cannot say so either way, so they were not checked and are not listed." | "後の変更のうち、少なくとも {count} 件は、このページを書き換えた可能性がありますが、その変更の記録からは書き換えたかどうか分からないため、確認しておらず、一覧にも載せていません。" |
| `moderate.later_moves_unfollowed` | under that list: the page was moved more often than the list follows; `{limit}` is how many moves it follows | "This page was moved more than {limit} times after this change, so the changes to the pages it was moved to after the last of those moves are not listed." | "この変更のあとで、このページは {limit} 回を超えて移動されたため、最後に追った移動より後の、移動先のページへの変更は一覧に載せていません。" |
| `moderate.later_unsettled` | on that form, when the record of who wrote what does not reach the change yet, so no list can be made | "The later changes that hold lines of this change could not be listed now, because the record of who wrote what does not reach this change yet. Hiding this change does not hide a later change that holds the same lines. Look again in a moment." | "この変更の行を含んでいる後の変更を、いま一覧にできませんでした。だれが何を書いたかの記録が、まだこの変更まで届いていないためです。この変更を非表示にしても、同じ行を含む後の変更は非表示になりません。しばらくしてからもう一度確認してください。" |
| `moderate.back` | the link back from that page | "Back to the moderation log" | "モデレーションのログに戻る" |
| `moderate.problem_no_part` | a problem: nothing was chosen to hide | "Choose what to hide." | "非表示にするものを選んでください。" |
| `moderate.problem_no_such_part` | a problem: the item has no such part | "This item has no such part. (The summary of an earlier revision of a proposal is not kept.)" | "この項目には、そのような部分がありません。（提案の前の修正版の要約は保存されていません。）" |
| `moderate.problem_already` | a problem: it is hidden already | "That is hidden already." | "すでに非表示です。" |
| `moderate.problem_note` | a problem: the note is not one line; `{limit}` is the most characters | "Write the note on one line of at most {limit} characters." | "メモは、{limit} 文字以内の 1 行で書いてください。" |
| `moderate.problem_changed` | a problem: the records changed meanwhile | "The records changed while you were doing this. Look again." | "操作している間に記録が変わりました。もう一度確認してください。" |
| `moderate.not_allowed` | under the outcome not allowed, on that page | "Only people who hold the role that moderates in this wiki can hide or restore. Nothing was changed." | "この Wiki でモデレーションを行える役割を持つ人だけが、非表示にしたり元に戻したりできます。何も変更していません。" |
| `moderate.unavailable` | under the outcome that the records could not be used | "This could not be done now. Nothing was changed. Try again later." | "いまは実行できませんでした。何も変更していません。しばらくしてからもう一度お試しください。" |
| `moderate.done_hidden` | the notice after a hiding | "Hidden. The moderation log shows it." | "非表示にしました。モデレーションのログに記録されています。" |
| `moderate.done_declined` | the notice after a hiding that also declined a proposal | "Hidden, and the proposal was declined with it. The moderation log shows both." | "非表示にし、提案も見送りました。モデレーションのログに両方が記録されています。" |
| `title.moderation_log` | the title of the moderation log | "Moderation log · {wiki} · {product}" | "モデレーションのログ · {wiki} · {product}" |
| `log.heading` | the heading of the moderation log | "Moderation log" | "モデレーションのログ" |
| `log.intro` | the first paragraph of the moderation log | "What was hidden and restored in this wiki: the item, why, which role and when. The hidden content is never shown here, and no one is named. Moderation here means hiding content, restricting an account for a time, and protecting a page." | "この Wiki で非表示にされたものと、元に戻されたものです。項目、理由、役割、日時を示します。非表示の内容はここには表示されず、だれの名前も示しません。ここでのモデレーションは、内容の非表示、アカウントの一時的な制限、ページの保護のことです。" |
| `log.none` | in the moderation log when nothing was hidden | "Nothing has been hidden here." | "ここで非表示にされたものはありません。" |
| `log.hidden` | the head of a row of the log for a hiding; `{item}` is what was hidden | "Hidden: {item}" | "非表示: {item}" |
| `log.restored` | the head of a row of the log for a restoring; `{item}` is what was restored | "Restored: {item}" | "元に戻した項目: {item}" |
| `log.declined` | in a row of the log: the hiding also declined a proposal | "The proposal was declined in the same act." | "同じ操作で、提案も見送られました。" |
| `log.note` | in a row of the log, for those who moderate; `{note}` is the moderator's note | "Note: {note}" | "メモ: {note}" |
| `log.act_id` | in a row of the log for a hiding, for those who moderate: the act's id, which the operator's `inklkunn wiki remove --act` takes (RFC 013 D-1); `{act}` is an opaque id | "Act: {act}" | "操作ID: {act}" |
| `log.older` | the link to older rows of the log | "Older entries" | "さらに前の記録" |
| `title.moderation_show` | the title of the page that shows hidden content | "Hidden content · {wiki} · {product}" | "非表示の内容 · {wiki} · {product}" |
| `show.heading` | the heading of that page | "Hidden content" | "非表示の内容" |
| `show.intro` | the first paragraph of that page | "You asked to see what is hidden. This was recorded in the audit trail, without the content. Do not copy it to a place where others can read it." | "非表示の内容の表示を求められました。この操作は、内容を含めずに、監査の記録に残りました。ほかの人が読める場所にはコピーしないでください。" |
| `show.text_label` | the label of the hidden text or summary | "Text" | "本文" |
| `show.author_label` | the label of the hidden author's name | "Author" | "作成者" |
| `show.files_label` | the heading of the hidden pages of a revision | "Pages" | "ページ" |
| `show.nothing` | on that page when the hiding had nothing to show | "There is nothing to show for this hiding." | "この非表示で表示できるものはありません。" |
| `removed.heading` | the heading of the page a removed page answers with (status 410), and of the page that offers to propose restoring it | "This page was removed" | "このページは削除されました" |
| `removed.body` | under that heading; `{title}` is the page's title, `{wiki}` the wiki's name | "The page {title} was removed from {wiki}." | "ページ「{title}」は {wiki} から削除されました。" |
| `removed.by_change` | under it: the change that removed the page, by its number in the view's history | "It was removed by change {number}." | "変更 {number} で削除されました。" |
| `removed.accepted_at` | under it, when the proposal the change names is one this wiki keeps; `{when}` is the moment it was accepted, in UTC | "The proposal that made the change was accepted on {when}." | "この変更をした提案は、{when} に受け入れられました。" |
| `removed.reason` | under it: what the removing change says of why, from the summary its proposal gave; `{reason}` is plain text | "Reason given: {reason}" | "示された理由: {reason}" |
| `removed.no_reason` | in place of that, when the summary is empty | "The change gives no reason." | "この変更には理由が書かれていません。" |
| `removed.link_change` | a way on from the page of a removed page: to the change that removed it | "Change {number}, which removed it" | "削除した変更 {number}" |
| `removed.link_proposal` | a way on from the page of a removed page: to the proposal the removing change names | "The proposal that removed it" | "削除した提案" |
| `removed.restore_link` | the link, to whoever may propose, that opens the form that makes the proposal that restores a removed page | "Propose restoring this page" | "このページの復元を提案する" |
| `removed.restore_not_text` | on the form that proposes restoring a removed page, instead of the offer: the page's last text is not text (or is larger than a page may be), so no proposal can restore it | "This page cannot be restored by a proposal, because its last text cannot be read as text. You can propose a new page with this title." | "このページの最後の本文はテキストとして読めないため、提案による復元はできません。同じタイトルで新しいページを提案できます。" |
| `removed.cannot_propose` | under the page of a removed page, to a person who may not propose: why there is no link; the sentences that follow say the reason as the refusal of a proposal does | "Restoring a page is proposed like any change, and you cannot propose changes in this wiki." | "ページの復元は、ほかの変更と同じく提案で行いますが、あなたはこの Wiki で変更を提案できません。" |
| `removed.raw` | the plain-text answer (status 410) of the content origin to a request for the source of a removed page | "This page was removed. Its source is no longer served. Open the page's address on the wiki to see when it was removed, and why." | "このページは削除されました。ソースはもう提供されていません。Wiki 上のこのページのアドレスを開くと、いつ、なぜ削除されたかが分かります。" |
| `restore.heading` | the heading of the form that makes the proposal that restores a removed page | "Propose restoring {title}" | "{title} の復元を提案する" |
| `restore.summary` | the default one-line summary of the draft that writes a removed page again with its last text, in the form's summary field (the person may change it); `{title}` is the page's title | "Restore: {title}" | "復元: {title}" |
| `restore.intro_rollback` | on that form, when the proposal is a rollback; `{number}` is the change that removed the page | "This opens a draft proposal that takes back change {number}, which removed the page. A draft is yours alone until you send it for review: you can read it and change it first." | "変更 {number}（このページを削除した変更）を取り消す下書きの提案を作成します。下書きはレビューに送るまであなただけが閲覧できます。先に内容を確認し、変更することもできます。" |
| `restore.intro_last_text` | on that form, when the proposal writes the page again with its last text; `{number}` is the change that removed the page | "This opens a draft proposal that writes the page again with the text it had before change {number} removed it. A draft is yours alone until you send it for review: you can read it and change it first." | "変更 {number} で削除される前の本文で、このページを作り直す下書きの提案を作成します。下書きはレビューに送るまであなただけが閲覧できます。先に内容を確認し、変更することもできます。" |
| `restore.open_draft` | the button of that form | "Open the draft" | "下書きを作成する" |
| `restore.changed` | a problem of that form: the way back offered when it was opened is no longer the one offered | "This page changed after you opened this form, so what the proposal would be has changed too. Read what is offered now, and ask again." | "このフォームを開いたあとにページの状況が変わり、提案の内容も変わりました。いま示されている内容を確認して、あらためて操作してください。" |
| `restore.back` | the way back from that form to the page that says the page was removed | "Back to the removed page" | "削除されたページに戻る" |
| `restore.text_hidden` | on that form, in place of the offer, when the text that restoring would write again was hidden by moderation (INV-13); `{pages}` is the titles of the pages whose text it is (only the titles, joined by commas) | "The last text of {pages} was hidden by moderation, so this form cannot restore it. You can propose a new page with this title instead." | "{pages} の最後の本文はモデレーションにより非表示にされているため、このフォームでは復元できません。代わりに、同じタイトルで新しいページを提案できます。" |
| `problem.page_gone.title` | the API's problem detail `page-gone` (status 410): the title | "The page was removed" | "ページは削除されました" |
| `problem.page_gone.detail` | the API's problem detail `page-gone`: the detail | "The page {page} was removed by change {change}. The members `change_id`, `proposal` and `reason` say which change, which proposal made it and why, and `restore` says whether restoring is offered to you: `offered` when you may propose changes in this wiki, `none` when you may not. Which way back there is, is for the form that restores to say." | "ページ {page} は、変更 {change} で削除されました。メンバー `change_id`、`proposal`、`reason` は、どの変更を、どの提案が、なぜ行ったかを示し、`restore` は、復元があなたに提供されているか（この Wiki で変更を提案できるなら `offered`、できないなら `none`）を示します。どの方法で復元するかは、復元のフォームが示します。" |
| `problem.page_gone.hint` | the API's problem detail `page-gone`: the hint | "To bring the page back, propose it again: when `restore` is `offered`, the page of this address in the wiki links to the form that proposes it." | "ページを元に戻すには、あらためて提案します。`restore` が `offered` のとき、Wiki 上のこのアドレスのページに、その提案を行うフォームへのリンクがあります。" |
| `claim.retired` | on a claim's page, under its heading, when the claim is retired | "This claim is retired. Its page, its sources and its history stay here, and it is no longer offered beside the paragraphs it is said in." | "この主張は役目を終えました。ページ、出典、履歴はここに残りますが、主張が書かれている段落のそばには示されなくなります。" |
| `claim.retired_reason` | under it: the reason the file gives, as plain text | "Why it was retired: {reason}" | "役目を終えた理由: {reason}" |
| `claim.retired_no_reason` | under it, in place of the reason, for a claim retired before the reason existed | "No reason was recorded." | "理由は記録されていません。" |
| `claim.source_retired` | on a claim's page, in the line of a source the claim cites that is retired; the reason the file gives, as plain text | "This source is retired: {reason}" | "この出典は役目を終えました: {reason}" |
| `claim.source_retired_no_reason` | the same, for a source retired without a reason recorded | "This source is retired. No reason was recorded." | "この出典は役目を終えました。理由は記録されていません。" |
| `curate.label_retire_claim` | the label of the choice on the curation form that retires the claim or takes its retirement back | "Whether the claim is retired" | "主張が役目を終えているかどうか" |
| `curate.label_retire_source` | the label of the same choice for a source of the claim | "Whether the source is retired" | "出典が役目を終えているかどうか" |
| `curate.retire_leave` | an option of that choice | "Leave it as it is" | "そのままにする" |
| `curate.retire_now` | an option of that choice, offered for what is not retired | "Retire it" | "役目を終えたことにする" |
| `curate.retire_back` | an option of that choice, offered for what is retired | "Take the retirement back" | "役目を終えた状態を取り消す" |
| `curate.retire_claim_hint` | under that choice on the claim | "A retired claim keeps its page, its sources and its history, and is no longer offered beside the paragraphs it is said in. Taking the retirement back puts the claim forward again." | "役目を終えた主張も、ページ、出典、履歴は残りますが、主張が書かれている段落のそばには示されなくなります。取り消すと、主張はあらためて提示された状態に戻ります。" |
| `curate.retire_source_hint` | under that choice on a source | "A retired source keeps its page and is marked on every claim that still cites it. It is no longer listed under the sources to review." | "役目を終えた出典も、ページは残り、その出典を引用している主張すべてに印が付きます。確認が必要な出典の一覧には載らなくなります。" |
| `curate.label_retire_reason` | the label of the field for the reason, on the claim and on each source | "Why it is retired" | "役目を終えた理由" |
| `curate.retire_reason_hint` | under that field | "One line, shown to everyone who reads it. It is needed when you retire it." | "1 行で書きます。読む人全員に示されます。役目を終えたことにする場合は必須です。" |
| `curate.retire_is` | under the choice, when what it is about is retired; the reason is plain text | "It is retired: {reason}" | "役目を終えています: {reason}" |
| `curate.retire_is_no_reason` | the same, when no reason was recorded | "It is retired. No reason was recorded." | "役目を終えています。理由は記録されていません。" |
| `curate.retire_reason_missing` | a problem of the curation form and of the write API: a retirement without a reason | "Say why you are retiring it: the reason is shown to everyone who reads it." | "役目を終えたことにする理由を書いてください。読む人全員に示されます。" |
| `know.change_retired_reason` | a line of the list of what a proposal changes in a claim or a source; the reason is plain text | "Why it is retired becomes: {reason}" | "役目を終えた理由は次のとおりになります: {reason}" |
| `know.change_retired_reason_cleared` | a line of that list: the reason is taken away | "No reason for its retirement is kept any more." | "役目を終えた理由は残らなくなります。" |
| `know.made_retired_reason` | under a claim or a source a proposal records, when it is recorded as retired; the reason is plain text | "Why it is retired: {reason}" | "役目を終えた理由: {reason}" |
| `know.source_life_active` | where a source stands in its life, inside a sentence | "in use" | "使われている" |
| `know.source_life_retired` | where a source stands in its life, inside a sentence | "retired" | "役目を終えた" |
| `invalid.knowledge_retired_unexplained` | on a proposal page and in the refusal of a send: a file retires a claim or a source and gives no reason | "A claim or a source this proposal retires has no reason. A retirement says why, so it is not sent." | "この提案が役目を終えたことにする主張または出典には、理由がありません。役目を終えたことには理由が必要なため、送信できません。" |
| `know.unreadable_by_moderate` | on a proposal page, a refused send and a refused revision, when the change writes over or takes away a file that cannot be read: who does that (RFC 006 D-10; it replaced *not offered in this version*) | "A file that cannot be read is replaced, with a file that can be read, or retired, by someone who may moderate this wiki." | "読み取れないファイルは、この Wiki でモデレーションを行える役割を持つ人が、読み取れるファイルに置き換えるか、役目を終えたことにして対応します。" |
| `health.knowledge_replace_link` | in the row of a file that cannot be read, for someone who may moderate the wiki: the link to the form that replaces the file or retires it | "Replace it or retire it" | "置き換える、または役目を終えたことにする" |
| `replace.heading` | the heading of the form that replaces a knowledge file that cannot be read, or retires it | "Replace a file that cannot be read" | "読み取れないファイルを置き換える" |
| `replace.intro` | under that heading; `{file}` is the file's place in the repository, plain text | "The wiki cannot read the file {file}, so nothing is read from it, and what it held is not known. You can write it again as a file that can be read, or retire it. The proposal is judged as every change to the knowledge files is, and someone who may accept it decides." | "Wiki はファイル {file} を読み取れないため、そこからは何も読み込まれず、何が書かれていたかも分かりません。読み取れるファイルとして書き直すか、役目を終えたことにできます。提案は、知識ファイルへのほかの変更と同じ基準で判定され、受け入れられる人が決めます。" |
| `replace.why` | under that intro, on the same form: why the wiki cannot read the file, by the rule it breaks (never anything the file said); `{rule}` is the sentence of that rule, the same the list of files that cannot be read gives | "Why the wiki cannot read it: {rule}" | "読み取れない理由: {rule}" |
| `replace.why_too_long` | in place of that rule's sentence, when the file is larger than a knowledge file may be; `{limit}` is the bound, in bytes | "The file is larger than the {limit} bytes a knowledge file may have." | "ファイルが、知識ファイルに許される {limit} バイトを超えています。" |
| `replace.choice_legend` | the legend of the choice on that form | "What to do with it" | "どうするか" |
| `replace.choice_write` | an option of that choice | "Write the file again" | "ファイルを書き直す" |
| `replace.choice_retire` | an option of that choice | "Retire it" | "役目を終えたことにする" |
| `replace.label_text` | the label of the field for the file's text on that form | "The whole file, as the wiki reads it" | "ファイルの全文（Wiki が読み取る形式）" |
| `replace.text_hint` | under that field | "The file keeps its name, and so its identifier. It has the keys of a claim or of a source and no others; the wiki says what is wrong with it when it cannot read it." | "ファイルの名前、つまり識別子は変わりません。主張または出典のキーだけを書いてください。読み取れない場合は、何が問題かを Wiki が示します。" |
| `replace.retire_hint` | under the choice, for the retirement of a file that cannot be read | "A file retired like this says nothing of what the unreadable one held. It keeps the identifier, and it is retired with the reason you give." | "このように役目を終えたことにしたファイルは、読み取れなかったファイルに何が書かれていたかには触れません。識別子は同じで、あなたが書く理由とともに役目を終えます。" |
| `replace.send` | the button of that form | "Send for review" | "レビューに送る" |
| `replace.problem_choice` | a problem of that form: no choice was made | "Choose what to do with the file." | "ファイルをどうするか選んでください。" |
| `replace.problem_text` | a problem of that form: the text written is not a file the wiki reads; `{rule}` is the sentence of the rule it breaks | "The file you wrote cannot be read either: {rule}" | "書かれたファイルも読み取れません: {rule}" |
| `replace.problem_reason` | a problem of that form: a retirement without a reason, or one that is not one line | "Say why you are retiring it: the reason is shown to everyone who reads it." | "役目を終えたことにする理由を書いてください。読む人全員に示されます。" |
| `replace.problem_nothing` | the page that answers a request to replace a file that cannot be read when the file is not one | "The wiki can read this file, or it is no knowledge file of this wiki, so there is nothing to replace." | "このファイルは Wiki が読み取れるか、この Wiki の知識ファイルではないため、置き換えるものはありません。" |
| `quota.appeals_day` | the name of the limit on appeals a person files in a day | "too many appeals in the last day" | "直近 1 日の申し立てが多すぎます" |
| `quota.appeals_open` | the name of the limit on appeals a wiki holds open | "too many appeals are waiting for a decision in this wiki" | "この Wiki で決定待ちの申し立てが多すぎます" |
| `quota.appeals_open_person` | the name of the limit on appeals one person holds open in a wiki | "too many of your appeals are waiting for a decision in this wiki" | "この Wiki で、あなたの決定待ちの申し立てが多すぎます" |
| `quota.reset_appeal_decided` | under a refusal by the limit on open appeals | "It resets when one of this wiki's open appeals is decided." | "この Wiki で決定待ちの申し立てのどれかが決定されると、リセットされます。" |
| `quota.reset_appeal_yours_decided` | under a refusal by the limit on one person's open appeals | "It resets when one of your open appeals is decided." | "あなたの決定待ちの申し立てのどれかが決定されると、リセットされます。" |
| `contest.link` | the link beside a decision that affects a person: it opens the form that appeals it | "Contest this" | "これに申し立てをする" |
| `contest.filed` | where a person may contest a decision and has: the appeal is waiting | "You have appealed this. It is waiting for a decision." | "これにはすでに申し立てをしています。決定を待っています。" |
| `title.contest` | the title of the form that appeals a decision | "Contest a decision · {wiki} · {product}" | "決定に申し立てをする · {wiki} · {product}" |
| `contest.heading` | the heading of that form | "Contest this decision" | "この決定に申し立てをする" |
| `contest.intro` | under the heading of that form | "Say, in your own words, why this should be reversed. Only you and the people who decide appeals can read what you write. It is decided once, by someone who did not take the action." | "この措置を取り消すべき理由を、ご自身の言葉で書いてください。書いた内容を読めるのは、あなたと、申し立てを決定する人だけです。決定は一度だけ行われ、その措置を行っていない人が決定します。" |
| `contest.text_label` | the label of the field of the appeal's text | "Your appeal" | "申し立ての内容" |
| `contest.text_hint` | under that field; `{limit}` is the most KiB of text | "Plain text, with line breaks if you need them, up to {limit} KiB." | "プレーンテキストで、必要なら改行も使えます。{limit} KiB までです。" |
| `contest.submit` | the button that files the appeal | "File the appeal" | "申し立てる" |
| `contest.back` | the way back from the form and from its refusals | "Back to my appeals" | "自分の申し立てに戻る" |
| `contest.proposal_link` | the link to the proposal an appeal or a decision is about | "The proposal" | "この提案" |
| `contest.done_filed` | on the page of a person's appeals after one was filed | "Your appeal was filed. The people who decide appeals can read it, and so can you." | "申し立てを受け付けました。読めるのは、申し立てを決定する人と、あなただけです。" |
| `contest.problem_empty` | beside the form: nothing was written | "Write what you want to say." | "申し立てる内容を書いてください。" |
| `contest.problem_long` | beside the form: the text is too long; `{limit}` is the most KiB | "The text is longer than {limit} KiB." | "文章が {limit} KiB を超えています。" |
| `contest.problem_chars` | beside the form: the text has a character that cannot be kept | "The text has a character that cannot be kept (a control or direction character). Remove it and try again." | "保存できない文字（制御文字または方向制御文字）が含まれています。取り除いてから、もう一度お試しください。" |
| `contest.nothing_heading` | the heading of the page for an action that cannot be contested by this person | "Nothing to contest here" | "申し立てできるものがありません" |
| `contest.nothing_body` | under that heading | "This decision is not about you, or it is no longer in force." | "この決定はあなたに関するものではないか、すでに効力がありません。" |
| `contest.already_open` | when a person appeals what they have appealed already | "You have already appealed this, and the appeal is waiting for a decision." | "これにはすでに申し立てをしていて、決定を待っています。" |
| `contest.what_decline` | on the list of what a person may contest, and on the form: a proposal of theirs was declined | "Your proposal was declined." | "あなたの提案は見送られました。" |
| `contest.what_tombstone` | the same: something they wrote was hidden; `{part}` is what was hidden, `{category}` the reason's category | "Something you wrote was hidden by moderation: {part}. Reason: {category}. Date: {date}." | "あなたが書いたものがモデレーションにより非表示になりました: {part}。理由: {category}。日時: {date}。" |
| `contest.what_restriction` | the same: they are restricted; `{reason}` is the reason they were given | "You are restricted until {date}. The reason given: {reason}" | "{date} まで制限を受けています。示された理由: {reason}" |
| `contest.what_protection` | the same: a temporary protection holds back a proposal of theirs; `{target}` is the page or namespace | "A temporary protection of {target} holds back a proposal of yours. It ends on {date}. The reason given: {reason}" | "{target} への一時的な保護が、あなたの提案を保留にしています。保護は {date} に終わります。示された理由: {reason}" |
| `contest.what_grant` | the same: their role was lowered or taken away; `{before}` and `{after}` are the roles | "Your role was changed from {before} to {after} on {date}." | "あなたの役割は、{date} に「{before}」から「{after}」に変更されました。" |
| `contest.no_role` | a role word in the sentence of a lowered role: no role at all | "no role" | "役割なし" |
| `appeals.mine_link` | the link to a person's own appeals, and the heading of that page | "My appeals" | "自分の申し立て" |
| `title.appeals_mine` | the title of that page | "My appeals · {wiki} · {product}" | "自分の申し立て · {wiki} · {product}" |
| `mine.intro` | the first paragraph of that page | "These are the appeals you made in this wiki, and what you can contest now. Only you and the people who decide appeals can read what you wrote." | "この Wiki でのあなたの申し立てと、いま申し立てができる決定です。書いた内容を読めるのは、あなたと、申し立てを決定する人だけです。" |
| `mine.contest_heading` | the heading of the list of what a person can contest | "What you can contest" | "申し立てができる決定" |
| `mine.contest_none` | under that heading when there is nothing | "Nothing that affects you can be contested now." | "いま申し立てができる決定はありません。" |
| `mine.removed_heading` | the heading of the list of a person's hidings whose content a permanent removal removed | "Removed for good" | "完全に削除されたもの" |
| `mine.removed` | one such hiding, said as removed; `{part}` is what was hidden, `{category}` the reason's category, `{date}` when it was hidden, `{removed}` when it was removed | "Something you wrote was hidden by moderation: {part}. Reason: {category}. Date: {date}. What it hid was later removed from this server for good, on {removed}. There is nothing to contest." | "あなたが書いたものがモデレーションにより非表示になりました: {part}。理由: {category}。日時: {date}。非表示になっていた内容は、その後 {removed} にこのサーバーから完全に削除されました。申し立てをする対象はありません。" |
| `mine.appeals_heading` | the heading of the list of a person's appeals | "Your appeals" | "あなたの申し立て" |
| `mine.appeals_none` | under that heading when there is none | "You have not made an appeal in this wiki." | "この Wiki で申し立てをしたことはありません。" |
| `mine.filed_on` | in a row of a person's appeals; `{kind}` is what it is against | "Appeal against {kind}, filed on {date}." | "申し立ての対象: {kind}。申し立てた日時: {date}。" |
| `mine.open` | in a row of a person's appeals while it waits | "Waiting for a decision." | "決定を待っています。" |
| `title.appeals` | the title of the page of the people who decide appeals | "Appeals · {wiki} · {product}" | "申し立て · {wiki} · {product}" |
| `appeals.heading` | the heading of that page, and the link to it | "Appeals" | "申し立て" |
| `appeals.intro` | the first paragraph of that page | "The appeals made in this wiki, for the people who decide them. Only the person who appealed and the people who decide appeals can read one. The moderation log says only that a hiding was appealed and how it ended." | "この Wiki で行われた申し立てです。決定する人のためのページです。申し立てを読めるのは、申し立てた本人と、申し立てを決定する人だけです。モデレーションのログには、非表示に申し立てがあったことと、その結果だけが示されます。" |
| `appeals.open_heading` | the heading of the appeals waiting for a decision | "Waiting for a decision" | "決定待ち" |
| `appeals.open_none` | under that heading when there are none | "No appeals are waiting." | "決定待ちの申し立てはありません。" |
| `appeals.open_more` | under the list of open appeals, when the list is cut: how many more are open; `{count}` is that number | "and {count} more open. It is listed when one of these is decided." / "and {count} more open. The ones that have waited longest are listed first; the rest are listed as these are decided." | "ほかに決定待ちの申し立てが {count} 件あります。待ち時間の長いものから順に表示しており、残りは、これらが決定されると表示されます。" |
| `appeals.decided_heading` | the heading of the appeals that were decided | "Decided" | "決定済み" |
| `appeals.decided_none` | under that heading when there are none | "No appeal has been decided yet." | "決定済みの申し立てはまだありません。" |
| `appeals.row_head` | the head of a row; `{person}` appealed, `{action}` is what it is against | "{person}: appeal against {action}" | "{person} の申し立て: {action}" |
| `appeals.kind_decline` | what an appeal can be against: the decline of a proposal; a phrase | "the decline of a proposal" | "提案の見送り" |
| `appeals.kind_tombstone` | what an appeal can be against: a hiding by moderation | "a hiding by moderation" | "モデレーションによる非表示" |
| `appeals.kind_restriction` | what an appeal can be against: a restriction | "a restriction" | "制限" |
| `appeals.kind_protection` | what an appeal can be against: a temporary protection | "a temporary protection" | "一時的な保護" |
| `appeals.kind_grant` | what an appeal can be against: a change of a role | "a change of a role" | "役割の変更" |
| `appeals.filed_by` | in a row of the page of the people who decide | "Filed by {person} on {date}." | "{person} が {date} に申し立てました。" |
| `appeals.action_by` | the same: who took the action that is appealed | "The action was taken by {person}." | "この措置は {person} が行いました。" |
| `appeals.action_by_operator` | the same, for an action no account took (a role given from the command line) | "The action was taken from the command line by the person who runs this server." | "この措置は、このサーバーの管理者がコマンドラインから行いました。" |
| `appeals.said_label` | above what the person wrote | "What they wrote" | "申し立ての内容" |
| `appeals.decision_upheld` | in a row of a decided appeal: the action stands | "Decided on {date} by {person}: the action stands. Reason: {reason}" | "{date} に {person} が決定しました: 措置は維持されます。理由: {reason}" |
| `appeals.decision_overturned` | in a row of a decided appeal: the action was reversed | "Decided on {date} by {person}: the action was reversed. Reason: {reason}" | "{date} に {person} が決定しました: 措置を取り消しました。理由: {reason}" |
| `appeals.decide_legend` | the legend of the form that decides an appeal | "Your decision" | "決定" |
| `appeals.decide_upheld` | the choice that leaves the action as it is | "The action stands" | "措置を維持する" |
| `appeals.decide_overturned` | the choice that reverses the action | "Reverse the action" | "措置を取り消す" |
| `appeals.decide_reason` | the label of the field of the reason of a decision | "Reason (one line; the person who appealed is told it)" | "理由（1 行。申し立てた人に伝えられます）" |
| `appeals.decide_submit` | the button that records the decision | "Decide" | "決定する" |
| `appeals.blocked_appellant` | in place of the form, for the person who appealed | "You made this appeal, so someone else decides it." | "これはあなたの申し立てなので、別の人が決定します。" |
| `appeals.blocked_actor` | in place of the form, for the person who took the action | "You took this action, so someone else decides the appeal against it." | "あなたが行った措置への申し立てなので、別の人が決定します。" |
| `appeals.done_upheld` | on the page after a decision that leaves the action as it is | "The decision was recorded: the action stands." | "決定を記録しました: 措置は維持されます。" |
| `appeals.done_overturned` | on the page after a decision that reverses the action | "The decision was recorded: the action was reversed." | "決定を記録しました: 措置を取り消しました。" |
| `appeals.done_reopened` | after that, when a proposal is held for review again | "The proposal is held for review again." | "提案は、再びレビュー待ちになりました。" |
| `appeals.back` | the way back to the page of the people who decide | "Back to the appeals" | "申し立てに戻る" |
| `appeals.problem_decision` | when a decision was not one of the two | "Choose whether the action stands or is reversed." | "措置を維持するか、取り消すかを選んでください。" |
| `appeals.refused_heading` | the heading of the page for a decision that was not recorded | "The decision was not recorded" | "決定は記録されていません" |
| `appeals.refused_no_such` | when there is no such appeal | "There is no such appeal." | "そのような申し立てはありません。" |
| `appeals.refused_decided` | when the appeal was decided in the meantime | "This appeal was decided in the meantime, so nothing was changed." | "この申し立ては、その間に決定されたため、何も変更していません。" |
| `appeals.moot_restriction` | why an overturn was refused: the restriction has ended | "This restriction has ended already, so there is nothing to reverse. You can still decide that the action stands." | "この制限はすでに終わっているため、取り消すものがありません。「措置を維持する」と決定することはできます。" |
| `appeals.moot_protection` | the same: the protection has ended | "This protection has ended already, so there is nothing to reverse. You can still decide that the action stands." | "この保護はすでに終わっているため、取り消すものがありません。「措置を維持する」と決定することはできます。" |
| `appeals.moot_role` | the same: the person's role changed since | "The person's role has changed since, and restoring the earlier one would undo that. Nothing was decided." | "その後、この人の役割が変わっており、以前の役割に戻すとその変更を取り消すことになります。何も決定していません。" |
| `appeals.moot_reach` | the same: the role to restore is above what the person deciding may grant | "Restoring this role is above what you may grant. Someone who may grant it decides this appeal. Nothing was decided." | "この役割に戻すことは、あなたが付与できる範囲を超えています。付与できる人が、この申し立てを決定します。何も決定していません。" |
| `appeals.moot_proposal` | the same: the proposal moved on since it was declined | "The proposal has changed since it was declined, so reopening it would undo something else. You can still decide that the action stands." | "提案は見送りの後に状態が変わっているため、再び開くと別の操作を取り消すことになります。「措置を維持する」と決定することはできます。" |
| `appeals.moot_hidden` | the same: the proposal's text is still hidden | "The proposal's latest text is still hidden by moderation, and a proposal nobody can read cannot be reviewed. Reverse that hiding first." | "この提案の最新の本文は、まだモデレーションにより非表示のままです。誰も読めない提案はレビューできません。先にその非表示を取り消してください。" |
| `appeals.moot_hiding` | the same: the hiding was reversed already | "This hiding has been reversed already, so there is nothing to reverse. You can still decide that the action stands." | "この非表示はすでに取り消されているため、取り消すものがありません。「措置を維持する」と決定することはできます。" |
| `appeals.moot_account_deleted` | the same: the account the action was about was deleted, so a role is not given back and its proposal is not reopened (RM-N16) | "The account this action was about has been deleted, so there is nothing to reverse. You can still decide that the action stands." | "この措置の対象のアカウントは削除されているため、取り消すものがありません。「措置を維持する」と決定することはできます。" |
| `log.appealed` | in a row of the moderation log: the hiding was appealed and the appeal waits | "This hiding was appealed. The appeal is waiting for a decision." | "この非表示には申し立てがあり、決定を待っています。" |
| `log.appeal_upheld` | the same: the appeal was decided and the hiding stands | "This hiding was appealed. The appeal was decided: the hiding stands." | "この非表示には申し立てがありました。決定は、非表示を維持するものでした。" |
| `log.appeal_overturned` | the same: the appeal was decided and the hiding was reversed | "This hiding was appealed. The appeal was decided: the hiding was reversed." | "この非表示には申し立てがありました。決定は、非表示を取り消すものでした。" |
| `log.restored_by_appeal` | in a row of the log for a restoring: it was made because an appeal was decided | "Restored because an appeal was decided." | "申し立ての決定により、元に戻しました。" |
| `title.policy` | the title of the page of the rules of a wiki; `{wiki}` is its name, `{product}` the product | "Rules · {wiki} · {product}" | "ルール · {wiki} · {product}" |
| `policy.heading` | the heading of the page of the rules of a wiki | "The rules of this wiki" | "この Wiki のルール" |
| `policy.intro` | under the heading of the page of the rules of a wiki | "These are the rules of this wiki: who may do what here, and how the rules themselves are changed. They are kept in the wiki's own files and change only by a proposal, like everything else here." | "ここに書かれているのは、この Wiki のルールです。ここで誰が何をできるか、そしてルール自体をどう変えるかを定めています。ルールは Wiki 自身のファイルとして保管され、ここにあるほかのものと同じく、提案を通してのみ変わります。" |
| `policy.defaults_note` | on the page of the rules, for a wiki that has no rules of its own yet | "This wiki has no rules of its own yet, so it follows the default rules. They are listed here." | "この Wiki には独自のルールがまだないため、既定のルールに従っています。次に一覧します。" |
| `policy.as_of` | on the page of the rules: the change that set them; `{change}` is a link to it | "These are the rules as set by the change {change}." | "以下は、変更 {change} で定められたルールです。" |
| `policy.unreadable_heading` | the heading of the note on the page of the rules when a file of the rules cannot be read | "The rules cannot be read" | "ルールを読み取れません" |
| `policy.unreadable_defaults` | on the page of the rules when a file of the rules cannot be read: what is listed is only the defaults | "Until they are repaired, every change is refused, and what is listed below is only what the default rules say." | "修復されるまで、すべての変更は拒否されます。以下に載せているのは、既定のルールの内容にすぎません。" |
| `policy.who_heading` | a heading on the page of the rules, and a group of the form that changes them: who may do what | "Who may do what" | "誰が何をできるか" |
| `policy.label_comment` | the label of who may comment, on the page of the rules and on the form that changes them | "Who may comment" | "コメントできる人" |
| `policy.label_propose` | the label of who may propose a change | "Who may propose a change" | "変更を提案できる人" |
| `policy.label_review` | the label of who may review a proposal | "Who may review a proposal" | "提案をレビューできる人" |
| `policy.label_create_view` | the label of who may create a view | "Who may create a view" | "ビューを作成できる人" |
| `policy.label_accept` | the label of who may accept a proposal | "Who may accept a proposal" | "提案を受け入れられる人" |
| `policy.label_moderate` | the label of who may moderate (hide, restrict and protect) | "Who may moderate (hide content, restrict an account for a time, protect a page)" | "モデレーションできる人（内容の非表示、アカウントの一時的な制限、ページの保護）" |
| `policy.label_decide_appeal` | the label of who decides an appeal | "Who decides an appeal" | "申し立てを決定する人" |
| `policy.label_grant` | the label of the highest role a maintainer may grant | "The highest role a maintainer may grant" | "メンテナーが付与できる最も高い役割" |
| `policy.label_entry` | the label of the role everyone who signs in holds without being granted it | "The role everyone who signs in holds" | "サインインした全員が持つ役割" |
| `policy.value_rung` | a value on the page of the rules: a role and every role above it; `{role}` is the role | "{role} or above" | "{role} 以上" |
| `policy.value_rung_top` | a value on the page of the rules: the highest role alone; `{role}` is the role | "{role} only" | "{role} のみ" |
| `policy.value_entry_none` | the value of the role everyone holds, when no role is given: people hold only what they are granted | "none: people hold only the role they are granted" | "なし: 付与された役割だけを持ちます" |
| `policy.value_grant_none` | the value of the highest role a maintainer may grant, when none: only admins grant | "none: only an admin grants a role" | "なし: 役割を付与できるのは管理者だけです" |
| `policy.value_grant_up_to` | the value of the highest role a maintainer may grant; `{role}` is the role | "up to {role}" | "{role} まで" |
| `policy.entry_no_effect` | beside the role everyone holds, for a wiki that only people who were granted a role can read: it has no effect in it | "This has no effect in this wiki: only people who were granted a role here can read it or take part." | "この Wiki では、これは効力がありません。この Wiki の役割を付与された人だけが、読んだり参加したりできます。" |
| `policy.accept_heading` | a heading on the page of the rules, and a group of the form that changes them: how a proposal is accepted | "How a proposal is accepted" | "提案が受け入れられる条件" |
| `policy.label_approvals` | the label of the approvals a proposal needs | "Approvals needed before a proposal is accepted" | "提案が受け入れられる前に必要な承認" |
| `policy.value_approvals` | the value of the approvals a proposal needs, when some are needed; `{count}` is how many | "{count} approval from someone other than the proposer" / "{count} approvals from people other than the proposer" | "{count} 件、提案者以外の人から" |
| `policy.value_approvals_none` | the value of the approvals a proposal needs, when none are | "none" | "なし" |
| `policy.label_self` | the label of whether a person may accept their own proposal | "Accepting your own proposal" | "自分の提案を自分で受け入れること" |
| `policy.value_self_never` | the value of accepting your own proposal: never | "never: a proposal is accepted by someone other than its proposer" | "不可: 提案を受け入れるのは、提案者以外の人です" |
| `policy.value_self_small` | the value of accepting your own proposal: a maintainer may while the wiki is small; `{limit}` is the number of maintainers below which it is so | "a maintainer may, while the wiki has fewer than {limit} maintainers" | "この Wiki のメンテナーが {limit} 人より少ない間は、メンテナーに限り可能" |
| `policy.label_review_after` | the label of how long a source goes before it is due for review | "A source is due for review after" | "出典の再確認が必要になるまでの期間" |
| `policy.value_review_days` | the value of the review interval, when the wiki sets one; `{days}` is the number of days | "{days} days" | "{days} 日" |
| `policy.value_review_server` | the value of the review interval, when the wiki sets none: the server's setting; `{days}` is the number of days | "{days} days, as this server is set" | "{days} 日（このサーバーの設定）" |
| `policy.promotion_heading` | a heading on the page of the rules, and a group of the form that changes them: what a wiki looks for before it grants a role | "What this wiki looks for before granting a role" | "役割を付与する前にこの Wiki が見ること" |
| `policy.promotion_note` | under the heading of the promotion texts: they are guidance and nothing promotes by them | "These are guidance for people. Nothing promotes anyone by them, no count turns into a role, and there is no score." | "これは人への案内です。これで誰かが昇格することはなく、数が役割に変わることも、点数もありません。" |
| `policy.label_promotion` | the label of the text a wiki gives for a role; `{role}` is the role | "Before this wiki grants {role}" | "この Wiki が {role} を付与する前に見ること" |
| `policy.promotion_none` | on the page of the rules: no role has such a text | "No role has a text of this kind." | "この種の文章がある役割はありません。" |
| `policy.change_heading` | a heading on the page of the rules, and a group of the form that changes them: how the rules are changed | "Changing these rules" | "このルールの変更" |
| `policy.label_change_rules` | the label of who may accept a change to the rules | "Who may accept a change to these rules" | "このルールの変更を受け入れられる人" |
| `policy.label_change_who` | the label of who may accept a change to who may change the rules | "Who may accept a change to who may change the rules" | "ルールを変えられる人の変更を受け入れられる人" |
| `policy.value_change_rules` | the value of who may accept a change to the rules: a role and a number of approvals; `{role}` is the role, `{count}` the approvals | "{role} or above, with {count} approval from someone other than the proposer" / "{role} or above, with {count} approvals from people other than the proposer" | "{role} 以上、提案者以外の人から {count} 件の承認" |
| `policy.value_change_who` | the value of who may accept a change to who may change the rules: an admin and a number of approvals; `{role}` is the role, `{count}` the approvals | "{role} only, with {count} approval from someone other than the proposer" / "{role} only, with {count} approvals from people other than the proposer" | "{role} のみ、提案者以外の人から {count} 件の承認" |
| `policy.hatch_note` | on the page of the rules: an admin can always change them | "An admin of this wiki can always change these rules without any approval, whatever they say. The record of the acceptance says so." | "この Wiki の管理者は、ルールの内容にかかわらず、承認なしでいつでもこのルールを変更できます。受け入れの記録には、その旨が残ります。" |
| `policy.protections_heading` | a heading on the page of the rules, and a group of the form that changes them: the protections | "Protections in force" | "有効な保護" |
| `policy.protections_intro` | under the heading of the protections: both kinds, in one list | "Pages and groups of pages whose changes need more before they are accepted: the ones the rules of this wiki set, and the ones moderators set for a time." | "受け入れる前により多くのことが必要なページとページ群です。この Wiki のルールによるものと、モデレーターが期間を定めて設けたものがあります。" |
| `policy.protections_none` | under the heading of the protections: there are none | "No protection is in force." | "有効な保護はありません。" |
| `policy.protections_self_note` | under the protections, when one asks for a review and a maintainer may accept their own proposal while the wiki is small | "Where a protection asks for a review, a proposal accepted by its own proposer does not meet it: while the wiki is small, a lone maintainer cannot both propose and accept a change to a protected page." | "保護が承認を求めている場合、提案者本人が受け入れても条件を満たしません。Wiki が小さい間でも、メンテナーが一人だけなら、保護されたページの変更を自分で提案して自分で受け入れることはできません。" |
| `policy.interwiki_heading` | a heading on the page of the rules: the prefixes that lead a link to another website | "Interwiki map" | "Wiki 間リンクの対応表" |
| `policy.interwiki_intro` | under that heading, once: what the map does and what a prefix that is not in it does | "A link written with one of these prefixes goes to the address shown, with the page title put in. A link with any other prefix stays a link to a page that does not exist." | "ここにある接頭辞を付けたリンクは、ページのタイトルを入れた、示されたアドレスに移動します。ほかの接頭辞のリンクは、存在しないページへのリンクのままです。" |
| `policy.interwiki_none` | under that heading, when the wiki has no map | "This wiki has no interwiki map." | "この Wiki には Wiki 間リンクの対応表がありません。" |
| `policy.interwiki_unavailable` | under that heading, when the map could not be read now | "The interwiki map could not be read now." | "Wiki 間リンクの対応表を、いま読み込めません。" |
| `policy.limits_heading` | a heading on the page of the rules: what the server allows any wiki | "Limits of this server" | "このサーバーの制限" |
| `policy.limits_intro` | under the heading of the limits | "The person who runs this server sets limits that no wiki's rules can go beyond." | "このサーバーの管理者は、どの Wiki のルールも超えられない制限を定めています。" |
| `policy.limit_entry` | a limit of the server: the highest role everyone who signs in may hold; `{role}` is the role | "The highest role the rules may give everyone who signs in: {role}" | "ルールがサインインした全員に与えられる最も高い役割: {role}" |
| `policy.limit_days` | a limit of the server: the longest a temporary protection or restriction may last; `{days}` is the number of days | "The longest a temporary protection or restriction may last: {days} days" | "一時的な保護や制限の最長期間: {days} 日" |
| `policy.lowered_entry` | on the page of the rules: a limit of the server lowers the role everyone holds; `{was}` is what the rules say, `{now}` what applies | "The rules say that everyone who signs in holds {was}, but this server allows at most {now}. So {now} is what applies." | "ルールではサインインした全員が {was} を持つとされていますが、このサーバーが許すのは {now} までです。そのため、{now} が適用されます。" |
| `policy.history_heading` | a heading on the page of the rules: why they are what they are | "Why the rules are what they are" | "ルールがこうなっている理由" |
| `policy.history_intro` | under the heading of the history of the rules | "Each change to the rules, newest first, with the proposal that made it." | "ルールの変更を新しい順に、それを行った提案とともに載せています。" |
| `policy.history_none` | under the heading of the history of the rules: no change is recorded | "No change to the rules is recorded." | "ルールの変更の記録はありません。" |
| `policy.history_row` | a change of the rules in the history; `{change}` is a link to the change, `{proposal}` a link to the proposal that made it | "{change}, by the proposal {proposal}" | "{change}、提案 {proposal} による" |
| `policy.history_row_alone` | a change of the rules in the history whose message names no proposal; `{change}` is a link to the change | "{change}" | "{change}" |
| `policy.history_repair` | in the history of the rules: a change that only cleared or made what stands where the rules' files belong | "This change cleared or made something where the files of the rules belong, and changed no rule." | "この変更は、ルールのファイルの置き場所にあったものを取り除くか作っただけで、ルールは変えていません。" |
| `policy.history_hidden` | in the history of the rules: the text of a rules file as this change wrote it is hidden by moderation | "The text of the rules in this change is hidden, so what it did is not shown." | "この変更に含まれるルールの本文は非表示のため、何を変えたかは表示していません。" |
| `policy.history_more` | in the history of the rules: more changes than are listed; `{count}` is how many more | "…and {count} more change of the rules." / "…and {count} more changes of the rules." | "…ほかに、ルールの変更が {count} 件あります。" |
| `policy.history_window` | in the history of the rules: older changes were not looked through; `{blocks}` is how many of the newest changes were | "Only the newest {blocks} changes of the wiki were looked through, so older changes of the rules are not listed." | "Wiki の新しい変更 {blocks} 件だけを調べたため、それより古いルールの変更は載せていません。" |
| `policy.history_unavailable` | in the history of the rules: it could not be read now | "The history of the rules could not be read now." | "ルールの履歴を今は読み取れません。" |
| `policy.protections_unavailable` | on the page of the rules: the protections could not be read now | "The protections could not be read now." | "保護を今は読み取れません。" |
| `policy.link_log` | a link on the page of the rules: the moderation log | "The moderation log" | "モデレーションの記録" |
| `policy.link_change` | a link on the page of the rules: the form that proposes a change to them | "Propose a change to these rules" | "このルールの変更を提案する" |
| `about.policy_link` | a link on a wiki's About page: the rules of the wiki | "The rules of this wiki" | "この Wiki のルール" |
| `policy.change_line` | one change of a rule, in a proposal and in the history of the rules; `{label}` names the rule, `{before}` and `{after}` are what it said and what it says | "{label}: {before} → {after}" | "{label}: {before} → {after}" |
| `policy.change_promotion_none` | in a change of the rules: a role has no text of this kind | "no text" | "文章なし" |
| `policy.change_protection_added` | in a change of the rules: a protection is added; `{protection}` says what it is | "Protection added: {protection}" | "保護を追加: {protection}" |
| `policy.change_protection_removed` | in a change of the rules: a protection is removed; `{protection}` says what it was | "Protection removed: {protection}" | "保護を削除: {protection}" |
| `policy.change_protection_changed` | in a change of the rules: a protection changed; `{before}` and `{after}` say what it was and what it is | "Protection changed: {before} → {after}" | "保護を変更: {before} → {after}" |
| `policy.change_interwiki_added` | in a change of the rules: a prefix is added to the interwiki map; `{prefix}` is the prefix, `{template}` the address it leads to | "Interwiki prefix added: {prefix} → {template}" | "Wiki 間リンクの接頭辞を追加: {prefix} → {template}" |
| `policy.change_interwiki_removed` | in a change of the rules: a prefix is removed from the interwiki map; `{template}` is the address it led to | "Interwiki prefix removed: {prefix} (it led to {template})" | "Wiki 間リンクの接頭辞を削除: {prefix}（移動先は {template} でした）" |
| `policy.change_interwiki_changed` | in a change of the rules: a prefix of the interwiki map leads somewhere else; `{before}` and `{after}` are the addresses | "Interwiki prefix changed: {prefix} led to {before} and now leads to {after}" | "Wiki 間リンクの接頭辞を変更: {prefix} の移動先を {before} から {after} に変更" |
| `policy.protection_page` | one protection in a sentence: a page; `{title}` is the page, `{asks}` what it asks, `{reason}` why | "The page {title}: {asks}. Reason: {reason}" | "ページ {title}: {asks}。理由: {reason}" |
| `policy.protection_namespace` | one protection in a sentence: the pages under a title and not the page of that title; `{title}` is the title, `{asks}` what it asks, `{reason}` why | "The pages under {title}/ (not the page {title}): {asks}. Reason: {reason}" | "{title}/ の下のページ（ページ {title} 自体は含みません）: {asks}。理由: {reason}" |
| `policy.protection_review` | what a protection asks, in one protection's sentence: a review | "a review by someone other than the proposer first" | "提案者以外の人によるレビューが先に必要" |
| `policy.protection_rung` | what a protection asks, in one protection's sentence: a role; `{role}` is the role | "only {role} or above accepts" | "{role} 以上だけが受け入れられる" |
| `governance.change_heading` | the heading, on a proposal's page, of what a change to the rules does, in sentences | "What this proposal changes in the rules" | "この提案がルールで変えること" |
| `governance.change_none` | on a proposal's page: a change to the rules' files that changes no rule | "This changes the file of the rules, but no rule says anything different." | "この提案はルールのファイルを変えますが、ルールの内容は変わりません。" |
| `governance.change_defaults` | on a proposal's page: a change that removes a file of the rules, so the default rules apply again | "This removes a file of the rules: the default rules apply again for what it set." | "この提案はルールのファイルを削除します。そのファイルで定めていた内容は、既定のルールに戻ります。" |
| `governance.change_unreadable` | on a proposal's page: the new text of a file of the rules cannot be read as rules; `{rule}` says why | "The new text of a file of the rules cannot be read as rules, and this proposal cannot be accepted: {rule}" | "ルールのファイルの新しい内容をルールとして読み取れないため、この提案は受け入れられません: {rule}" |
| `governance.needs` | on a proposal's page: what accepting a change to the rules takes; `{rule}` is the sentence of the value | "Accepting this change takes: {rule}." | "この変更を受け入れるのに必要なもの: {rule}" |
| `governance.hatch_you` | on a proposal's page, to an admin of the wiki: they may accept a change to the rules without approvals | "You are an admin of this wiki, so you may accept this change without any approval. The record of the acceptance will say so." | "あなたはこの Wiki の管理者なので、この変更は承認なしで受け入れられます。受け入れの記録には、その旨が残ります。" |
| `title.policy_edit` | the title of the form that proposes a change to the rules; `{wiki}` is the wiki's name, `{product}` the product | "Propose a change to the rules · {wiki} · {product}" | "ルールの変更を提案 · {wiki} · {product}" |
| `policy_edit.heading` | the heading of the form that proposes a change to the rules | "Propose a change to the rules" | "ルールの変更を提案する" |
| `policy_edit.intro` | under the heading of the form that proposes a change to the rules | "Change what you want, and send it as a proposal. It is reviewed and accepted like any other proposal, and the rules change only when it is accepted." | "変えたい項目を直して、提案として送ります。提案はほかの提案と同じようにレビューされ、受け入れられた時点で初めてルールが変わります。" |
| `policy_edit.who_note` | on the form that proposes a change to the rules: who may send one | "Anyone who may propose can send a change to the rules. Who may accept it is set by the rules themselves." | "提案できる人なら誰でも、ルールの変更を送れます。受け入れられる人は、ルール自体が定めています。" |
| `policy_edit.accept_note` | on the form that proposes a change to the rules: what accepting it takes; `{rule}` is the sentence of the value | "Accepting a change to the rules takes: {rule}." | "ルールの変更を受け入れるのに必要なもの: {rule}" |
| `policy_edit.repair_note` | on the form that proposes a change to the rules, for an admin, when a file of the rules cannot be read | "The rules cannot be read, so the form starts from the default rules. Only an admin of the wiki can send the repair, and nothing else in the wiki can be changed until it is accepted." | "ルールを読み取れないため、このフォームは既定のルールから始まります。修復を送れるのはこの Wiki の管理者だけで、受け入れられるまで、Wiki のほかのものは変更できません。" |
| `policy_edit.repair_not_admin` | on the form that proposes a change to the rules, for someone who is not an admin, when a file of the rules cannot be read | "The rules cannot be read. Only an admin of the wiki can propose the repair." | "ルールを読み取れません。修復を提案できるのは、この Wiki の管理者だけです。" |
| `policy_edit.entry_hint` | beside the role everyone holds, on the form: what the server allows; `{role}` is the highest role | "This server allows at most {role} here." | "このサーバーで許されるのは {role} までです。" |
| `policy_edit.approvals_hint` | beside the approvals a proposal needs, on the form; `{max}` is the most | "A whole number from 0 to {max}." | "0 から {max} までの整数です。" |
| `policy_edit.review_hint` | beside the review interval, on the form; `{max}` is the most days, `{days}` is the server's setting | "A number of days, 1 to {max}. Leave it empty to use this server's setting ({days} days)." | "日数で、1 から {max} までです。空にすると、このサーバーの設定（{days} 日）が使われます。" |
| `policy_edit.promotion_hint` | beside a role's text, on the form | "Guidance for people, shown beside the role. Nothing promotes anyone by it. Leave it empty for none." | "人への案内として、役割の横に表示されます。これで誰かが昇格することはありません。空にすると、文章なしになります。" |
| `policy_edit.protect_intro` | under the heading of the protections, on the form | "A protection asks more of whoever accepts a change to the pages it covers. A protection on the pages under a title covers those pages, and not the page of the same name: protect that page itself to cover it." | "保護は、対象のページへの変更を受け入れる人に、より多くのことを求めます。タイトルの下のページへの保護は、それらのページだけが対象で、同じ名前のページは含みません。そのページも保護するには、そのページ自体を保護してください。" |
| `policy_edit.protect_row` | the legend of one protection's row, on the form; `{number}` is its place in the list | "Protection {number}" | "保護 {number}" |
| `policy_edit.protect_kind_label` | the label of what one protection covers, on the form | "What it covers" | "対象" |
| `policy_edit.protect_kind_page` | an option of what a protection covers: one page | "One page" | "1 ページ" |
| `policy_edit.protect_kind_namespace` | an option of what a protection covers: the pages under a title | "The pages under a title, and not the page of that title" | "タイトルの下のページ（そのタイトルのページ自体は含まない）" |
| `policy_edit.protect_title_label` | the label of a protection's title, on the form | "Title" | "タイトル" |
| `policy_edit.protect_asks_label` | the label of what a protection asks, on the form | "What it asks" | "求めること" |
| `policy_edit.protect_reason_label` | the label of a protection's reason, on the form | "Reason, shown to everyone who may read the page" | "理由（そのページを読める人全員に表示されます）" |
| `policy_edit.protect_remove` | the button that removes one protection's row, on the form | "Remove this protection" | "この保護を削除" |
| `policy_edit.protect_add` | the button that adds an empty protection's row, on the form | "Add a protection" | "保護を追加" |
| `policy_edit.interwiki_intro` | under the heading of the interwiki map, on the form: what a row is, what a prefix and an address are; `{placeholder}` is the page title's place as it is written in an address | "A link whose prefix is in this map goes to the address given, with the page title put in where {placeholder} stands. A prefix is made of letters, digits and hyphens, and cannot be how the titles of some pages of this wiki begin. An address is a web address that begins with https, and holds {placeholder} once. Remove every row for a wiki with no map." | "この対応表にある接頭辞を付けたリンクは、{placeholder} の場所にページのタイトルを入れた、指定のアドレスに移動します。接頭辞には英字、数字、ハイフンが使え、この Wiki の一部のページのタイトルの先頭と同じにはできません。アドレスは https で始まるウェブのアドレスで、{placeholder} を 1 つだけ含めます。すべての行を削除すると、対応表のない Wiki になります。" |
| `policy_edit.interwiki_row` | the legend of one prefix's row on the form; `{number}` is the row's number | "Interwiki prefix {number}" | "Wiki 間リンクの接頭辞 {number}" |
| `policy_edit.interwiki_prefix_label` | the label of the prefix on a row of the interwiki map, on the form | "Prefix" | "接頭辞" |
| `policy_edit.interwiki_template_label` | the label of the address on a row of the interwiki map, on the form; `{placeholder}` is the page title's place as it is written in an address | "Address, with {placeholder} where the page title goes" | "アドレス（ページのタイトルを入れる場所に {placeholder} を書きます）" |
| `policy_edit.interwiki_remove` | the button that removes a row of the interwiki map, on the form | "Remove this prefix" | "この接頭辞を削除" |
| `policy_edit.interwiki_add` | the button that adds an empty row to the interwiki map, on the form | "Add an interwiki prefix" | "Wiki 間リンクの接頭辞を追加" |
| `policy_edit.interwiki_prefix_characters` | beside a prefix of the interwiki map on the form: it has a character a prefix cannot have | "A prefix is made of letters (a to z), digits and hyphens only." | "接頭辞に使えるのは、英字（a から z）、数字、ハイフンだけです。" |
| `policy_edit.interwiki_prefix_long` | beside a prefix of the interwiki map on the form: it is too long; `{max}` is the most characters | "A prefix has at most {max} characters." | "接頭辞は {max} 文字までです。" |
| `policy_edit.interwiki_template_long` | beside an address of the interwiki map on the form: it is too long; `{max}` is the most characters | "An address has at most {max} characters." | "アドレスは {max} 文字までです。" |
| `policy_edit.interwiki_repeated` | beside a prefix of the interwiki map on the form: another row has the same prefix | "Another row has this prefix. A prefix leads to one address." | "別の行に同じ接頭辞があります。1 つの接頭辞が移動できるアドレスは 1 つです。" |
| `policy_edit.interwiki_too_many` | on the form, about the interwiki map as a whole: it has too many prefixes; `{max}` is the most | "An interwiki map has at most {max} prefixes." | "Wiki 間リンクの対応表の接頭辞は {max} 個までです。" |
| `policy_edit.summary_default` | the summary a proposal of a change to the rules starts with, on the form | "Change the rules of this wiki" | "この Wiki のルールを変更する" |
| `policy_edit.summary_defaults` | the summary a proposal to go back to the default rules starts with | "Go back to the default rules of this wiki" | "この Wiki のルールを既定に戻す" |
| `policy_edit.send` | the button that sends the change to the rules as a proposal | "Send as a proposal" | "提案として送る" |
| `policy_edit.defaults_button` | the button that proposes going back to the default rules | "Propose going back to the default rules" | "既定のルールに戻す提案をする" |
| `policy_edit.unchanged` | on the form that proposes a change to the rules: nothing was changed, so no proposal was made | "Nothing was changed, so no proposal was made. Change something, and send it again." | "何も変更していないため、提案は作られませんでした。何かを変更してから、もう一度送ってください。" |
| `policy_edit.defaults_unchanged` | on the form that proposes a change to the rules: the wiki already follows the default rules | "This wiki already follows the default rules, so there is nothing to go back to." | "この Wiki はすでに既定のルールに従っているため、戻すものがありません。" |
| `policy_edit.problem_number` | beside a control of the form that takes a number: what was typed is not a whole number | "This must be a whole number." | "整数で入力してください。" |
| `policy_edit.refusal_wrong_shape` | beside a control of the form: the value is not of the kind the setting takes | "This is not a value this setting takes." | "この設定が受け付ける値ではありません。" |
| `policy_edit.refusal_unknown_value` | beside a control of the form: the value is not one of the options | "Choose one of the options." | "選択肢の中から選んでください。" |
| `policy_edit.refusal_out_of_range` | beside a control of the form: the number is outside what the setting allows | "This number is outside what this setting allows." | "この数は、この設定で許される範囲の外です。" |
| `policy_edit.refusal_bounds` | beside a control of the form: the text is too long or there are too many entries | "This is too long, or there are too many." | "長すぎるか、数が多すぎます。" |
| `policy_edit.refusal_forbidden` | beside a control of the form: the text holds a character that cannot be used | "This holds a character that cannot be used here (a control or direction character, or a line break). Write it on one line." | "ここでは使えない文字（制御文字、文字方向の文字、改行）が含まれています。1 行で書いてください。" |
| `policy_edit.refusal_missing` | beside a control of the form: it cannot be empty | "This cannot be empty." | "空にはできません。" |
| `policy_edit.refusal_duplicate` | beside a control of the form: the same page or title is protected twice | "This page or title is protected more than once." | "このページまたはタイトルは、複数回保護されています。" |
| `policy_edit.refusal_order_propose` | beside a control of the form: the role that proposes is above the role that reviews | "The role that may propose must not be above the role that may review: someone could propose what nobody they could ask may review." | "提案できる役割は、レビューできる役割より上であってはなりません。そうなると、頼める相手の誰もレビューできない提案を出せてしまいます。" |
| `policy_edit.refusal_order_review` | beside a control of the form: the role that reviews is above the role that accepts | "The role that may review must not be above the role that may accept: someone could accept what they may not review." | "レビューできる役割は、受け入れられる役割より上であってはなりません。そうなると、自分がレビューできない提案を受け入れられてしまいます。" |
| `policy_edit.refusal_order_moderate` | beside a control of the form: the role that moderates is below reviewer | "The role that may moderate must be reviewer or above: someone who may not review proposals could hide what is in them." | "モデレーションできる役割は、レビュアー以上でなければなりません。そうでないと、提案をレビューできない人が、その中身を非表示にできてしまいます。" |
| `policy_edit.refusal_order_decide_appeal` | beside a control of the form: the role that decides appeals is below the role that moderates | "The role that decides appeals must be at least the role that may moderate: otherwise someone could undo what a moderator did." | "申し立てを判断する役割は、モデレーションできる役割以上でなければなりません。そうでないと、モデレーターの措置を取り消せてしまいます。" |
| `policy_edit.refusal_limit_entry` | beside a control of the form: the role is above what the server allows; `{role}` is the highest it allows | "This server allows at most {role} here." | "このサーバーで許されるのは {role} までです。" |
| `policy_edit.refusal_limit_days` | beside a control of the form: a period is longer than the server allows; `{days}` is the most days | "A period is longer than this server allows ({days} days)." | "期間が、このサーバーで許される長さ（{days} 日）を超えています。" |
| `authority.under_rules` | after a decision: the rules it was made under; `{change}` is a link to the change that set them | "under the rules as of {change}" | "変更 {change} の時点" |
| `authority.under_defaults` | after a decision: it was made under the default rules, because the wiki had no rules of its own | "under the default rules" | "既定のルール" |
| `authority.unrecorded` | after a decision made before the role and the rules were kept with it | "The role and the rules this was decided under were not recorded." | "これを決定したときの役割とルールは、記録されていません。" |
| `authority.accepted` | on a proposal's page: who accepted it; `{person}` is the person, `{role}` their role, `{authority}` the rules it was decided under | "Accepted by {person} ({role}), {authority}." | "{person}（{role}）が受け入れました。適用されたルール: {authority}。" |
| `authority.accepted_hatch` | on a proposal's page: who accepted a change to the rules as an admin, with no approvals; `{person}`, `{role}` and `{authority}` as for an acceptance | "Accepted by {person} ({role}) as an admin of the wiki, with no approvals asked, {authority}." | "{person}（{role}）がこの Wiki の管理者として、承認を求めずに受け入れました。適用されたルール: {authority}。" |
| `authority.reviewed` | beside a reviewer's decision on a proposal's page, and beside the decision of an appeal on the appeals page and on *My appeals*: the role they held and the rules (the change that set them is linked); `{role}` is the role, `{authority}` the rules | "Decided as {role}, {authority}." | "{role} として決定しました。適用されたルール: {authority}。" |
| `authority.done` | in a row of the moderation log: the rules the act was done under; `{authority}` is the rules | "Done {authority}." | "適用されたルール: {authority}。" |
| `authority.set_by` | beside a temporary protection: the role of whoever put it in place and the rules; `{role}` is the role, `{authority}` the rules | "Put in place by a person holding {role}, {authority}." | "{role} の人が設けました。適用されたルール: {authority}。" |
| `authority.restriction` | on the page of a restricted person's standing and the list of the restricted: the role of whoever set it and the rules; `{role}` is the role, `{authority}` the rules | "Set by a person holding {role}, {authority}." | "{role} の人が設定しました。適用されたルール: {authority}。" |
| `policy_edit.label_change_approvals` | the label of the approvals a change to the rules needs, on the form | "Approvals a change to these rules needs, from people other than the proposer" | "このルールの変更に必要な承認の数（提案者以外の人から）" |
| `policy_edit.label_change_who_approvals` | the label of the approvals a change to who may change the rules needs, on the form | "Approvals a change to who may change the rules needs (an admin accepts it)" | "ルールを変えられる人の変更に必要な承認の数（受け入れるのは管理者です）" |
| `policy_edit.refusal_title` | beside the title of a protection, on the form: it is not written as a page is named | "Write the title as the page is named: no slash at the start or the end, no empty part, and no part that is only a dot or two dots." | "ページの名前のとおりに書いてください。先頭や末尾にスラッシュを付けず、空の部分や、ドットだけの部分を含めないでください。" |
| `outcome.summary_hidden` | the outcome of an acceptance refused because the summary of the proposal's latest revision is hidden by moderation (it would be written into the change) | "Not signed: its summary is hidden" | "署名されませんでした: 概要が非表示です" |
| `outcome_note.summary_hidden` | under that outcome: the proposer revises the summary first; nothing was changed | "The summary of this proposal is hidden; the proposer revises it first. Nothing was changed, and the proposal is still held for review." | "この提案の概要は非表示になっています。まず提案者が修正版を出してください。何も変更しておらず、提案はレビュー待ちで保持されたままです。" |
| `file.hidden` | the plain-text answer (status 410) of the content origin to a request for a file that moderation hid (RFC 011 D-2) | "This file is hidden by moderation." | "このファイルはモデレーションにより非表示になっています。" |
| `file.embed_hidden` | in a page, in place of an image that moderation hid: what is hidden, why, by which role and when, never a name (RFC 011 D-3, D-6); `{category}` is the reason, `{role}` the role that hid it, `{date}` when | "A file is hidden by moderation. Reason: {category}. Role: {role}. Date: {date}." | "モデレーションにより非表示のファイル。理由: {category}。役割: {role}。日時: {date}。" |
| `file.embed_pending` | in a page, in place of an image whose file cannot be checked yet (whose it is has not been settled; nothing is hidden, and nothing is shown until it is) (RFC 011 D-3) | "This file has not been checked yet." | "このファイルはまだ確認されていません。" |
| `file.embed_changed` | in an older version of a page, in place of an image whose file has been changed since that version (RFC 011 D-1); a link to the page about the file, once there is one | "This file has changed since this version; see the current one." | "このファイルはその後変更されました。現在のファイルをご覧ください。" |
| `file.embed_removed` | in an older version of a page, in place of an image whose file has been removed since that version (RFC 011 D-1) | "This file has since been removed." | "このファイルはその後削除されました。" |
| `file.embed_unavailable` | in a page of a restricted wiki, in place of an image, when this server has no content-address key and so can write no address for it (RFC 011 D-4, D-7) | "This file cannot be shown here." | "このファイルはここでは表示できません。" |
| `file.too_large` | the plain-text answer (status 413) of the content origin to a request for a file larger than the operator's limit (`INKLKUNN_FILE_MAX_BYTES`) (RFC 011 D-2) | "This file is too large to be served." | "このファイルは大きすぎるため、配信できません。" |
| `file.busy` | the plain-text answer (status 503, with a wait) of the content origin to a request for a file when files are already being served to as many readers as the server allows at once; pages are not affected (RFC 011 D-2) | "Files are being served to many readers just now. Try again in a little while." | "ただいまファイルの配信が混み合っています。しばらくしてから、もう一度お試しください。" |
| `attachment.heading` | the heading and the title of the page about one file of the wiki (RFC 011 D-5); `{name}` is the file's name | "File {name}" | "ファイル {name}" |
| `attachment.name` | on that page: the file's name | "Name: {name}" | "名前: {name}" |
| `attachment.size` | on that page: the file's size, as a size is said (`{size}`) | "Size: {size}" | "サイズ: {size}" |
| `attachment.type` | on that page: the file's type as its name says it (`{type}`, a media type, written as it is) | "Type: {type}" | "種類: {type}" |
| `attachment.preview_alt` | the alternative text of the image the page shows of a file that is an image | "Preview of {name}" | "{name} のプレビュー" |
| `attachment.download` | on that page, for a file that is not an image: it is saved by the browser, never shown (a download is one deliberate step) | "This file is not shown in the wiki. Download it to open it." | "このファイルは Wiki 上には表示されません。ダウンロードして開いてください。" |
| `attachment.download_link` | on that page: the link that fetches the file from the content origin | "Download {name}" | "{name} をダウンロード" |
| `attachment.license` | on that page: the license the file's own note (its sidecar) states; the text is shown as written, an address in it is not a link | "License: {license}" | "ライセンス: {license}" |
| `attachment.license_wiki` | on that page, for a file whose note states no license: the wiki's license applies (`{license}`) | "No license is recorded for this file. The wiki's license applies: {license}" | "このファイルにはライセンスの記録がありません。Wiki のライセンスが適用されます: {license}" |
| `attachment.attribution` | on that page: the attribution the file's note states, shown as written | "Attribution: {attribution}" | "帰属表示: {attribution}" |
| `attachment.source` | on that page: where the file came from, as its note states it, shown as written | "Source: {source}" | "出典: {source}" |
| `attachment.sidecar_hidden` | on that page: moderation hid the file's note about its license and attribution, and none of it is given | "This file's license and attribution information is hidden by moderation." | "このファイルのライセンスと帰属表示の情報は、モデレーションにより非表示になっています。" |
| `attachment.sidecar_unreadable` | on that page: the file's note cannot be read as text within a page's size | "This file's license and attribution information cannot be read." | "このファイルのライセンスと帰属表示の情報を読み取れません。" |
| `attachment.last_change` | on that page: the link to the change that last wrote the file | "Latest change to this file" | "このファイルの最新の変更" |
| `attachment.hide_link` | on that page and on the form it leads to, for the people who moderate: hide the one file (and its note) | "Hide this file" | "このファイルを非表示にする" |
| `attachment.remove_link` | on that page and on the form it leads to, for the people who moderate: propose removing the file with its note | "Propose removing this file" | "このファイルの削除を提案する" |
| `attachment.hide_intro` | on the form that hides one file: what hiding does (`{name}` is the file) | "Hiding {name} takes the file and its license information out of the wiki's pages, the file's address and the wiki's exports, at once and for everyone. It can be restored from the moderation log." | "{name} を非表示にすると、このファイルとそのライセンス情報は、Wiki のページ、ファイルのアドレス、エクスポートのすべてからすぐに取り除かれ、誰にも表示されなくなります。モデレーションログから元に戻せます。" |
| `attachment.remove_intro` | on the form that proposes removing one file: what it sends (a proposal held for review; nothing changes until it is accepted) | "This sends a proposal to remove {name} and its license information. Nothing changes until the proposal is reviewed and accepted." | "{name} とそのライセンス情報を削除する提案を送ります。提案がレビューで承認されるまで、何も変わりません。" |
| `attachment.pages_intro` | over the list of pages that show or link to a file, on that form and on the proposal that removes it | "Pages that currently show or link to this file:" | "現在このファイルを表示またはリンクしているページ:" |
| `attachment.pages_none` | where that list is empty | "No page currently shows or links to this file." | "現在このファイルを表示またはリンクしているページはありません。" |
| `attachment.pages_unknown` | where that list could not be made just now | "The pages that show this file cannot be listed right now." | "このファイルを表示しているページの一覧を、現在取得できません。" |
| `attachment.remove_summary` | the summary a removal's draft starts with, which the person may change | "Remove the file {name}" | "ファイル {name} を削除" |
| `attachment.remove_summary_hidden` | the summary a removal's draft starts with when the file is hidden by moderation: **the name of a hidden file is the moderate rung's alone** (N-4), and a summary is listed to everyone | "Remove a file that is hidden" | "非表示のファイルを削除" |
| `attachment.remove_button` | the button of the form that proposes removing a file | "Send the proposal" | "提案を送る" |
| `attachment.remove_gone` | where the file was no longer there when the form was sent: nothing was proposed | "This file is no longer there. No proposal was sent." | "このファイルはすでにありません。提案は送られていません。" |
| `proposal.files_heading` | on a proposal's page: the heading of the files it removes | "Files removed" | "削除するファイル" |
| `proposal.removes_file` | on a proposal's page: a file it removes, with no note (`{name}`) | "Removes the file {name}." | "ファイル {name} を削除します。" |
| `proposal.removes_file_note` | on a proposal's page: a file it removes together with its license note | "Removes the file {name} and its license information." | "ファイル {name} とそのライセンス情報を削除します。" |
| `proposal.removes_hidden_file` | on a proposal's page: a file it removes, when moderation hides the file, for everyone who may not moderate (N-4) | "Removes a file (hidden)." | "ファイル（非表示）を削除します。" |
| `proposal.removes_hidden_file_note` | as above, together with its license note | "Removes a file (hidden) and its license information." | "ファイル（非表示）とそのライセンス情報を削除します。" |
| `moderate.item_file` | in the moderation log and on its forms: what a hide or a restore of one file is about (`{name}`); the record's own kind is a storage token and is never shown | "The file {name}" | "ファイル {name}" |
| `moderate.item_a_file` | in the moderation log, to everyone but the people who moderate: what a hide or a restore of one file is about, **without the file's name** (a name can be what is hidden; the people who moderate read it in `moderate.item_file`) | "A file" | "ファイル" |
| `file.link_expired` | the plain-text answer (status 403) of the content origin to a request for a file or a page's source of a restricted wiki whose signed address is genuine and is over: it says only that, since only someone once given the address holds one (RFC 011 D-4) | "This link has expired; reload the page." | "このリンクの有効期限が切れました。ページを再読み込みしてください。" |

## 3. Words the interface does not say

### 3.1 Retired words

The version-control vocabulary never appears in a message, in either language, **except inside an
explanation the reader opens on demand** (a message whose key starts `explain.`, shown only inside a native
`<details>`). English words are matched whole, whatever their case, and not inside a `{placeholder}`; a
Japanese term is matched anywhere in the text. A legitimate exception goes in
`crates/inklkunn-web/tests/retired_words.allow`, with its reason.

| Retired in English | Retired in Japanese | Say instead | Why |
|---|---|---|---|
| seal, seals, sealed, unsealed, sealing | シール, 封印 | signed into the history | prikk's verb for a maintainer signing work into the history; a reader knows "signed" |
| commit, commits, committed, committing | コミット | change (a recorded step); save (an action in a form) | A version-control verb; a wiki reader sees changes |
| rebase, rebases, rebased | リベース | re-authored against the current page | What the wiki does when the page moved under a proposal (WEB-04); the reader is told the result |
| patch, patches | パッチ | change (the recorded step); edit (a part of a change) | prikk's smallest edit; one word, "change", for what the reader sees |
| block, blocks | ブロック | change | prikk's recorded unit of history; the glossary's word is "change" |
| ref, refs | リファレンス | view | A version-control name for a branch or a tag; the wiki's word is "view" |
| conflict, conflicts, conflicting | コンフリクト | the changes overlap | A version-control name; the word of an acceptance that stops is "changes overlap" (RFC 004 D-12), and a person, not the service, decides what to keep |
| merge, merges, merged, merging | マージ | re-authored against the current page; combined | A version-control verb; the reader is told the result (re-authored, or the places that overlap), not the operation |
| true, false | 真実, 虚偽 | what the sources do (supports, challenges) and the status people decided | The wiki records how a source bears on a claim and what people decided; it never says that a claim is true or false (RFC 005 part 2 D-7) |
| proven, canonical, official | 証明済み, 正典, 公式 | the default view; supports, challenges | Nothing is proven, and no view or claim is called canonical or official (RFC 005 part 2 D-7, D-9) |
| adopted | 採用済み | the default view | A view is not adopted by anyone: the shipped word for the view shown when none is named is the default view (RFC 005 part 2 D-9) |
| verified | 検証済み | signed into the history | prikk's word for the history alone: only the verification badge and the verification page say it, so a reader cannot take a claim for something that was verified (RFC 005 part 2 D-7) |

### 3.2 Japanese: one rendering per meaning, and the typography

The Japanese catalog was signed off by the owner on 2026-11-19 under the architect's final check (maintenance M60).
The check settled **one rendering per meaning** (the rows of section 1 marked *Named by the architect's final
check*), and the table below lists the renderings it replaced, so that a later message cannot bring one back.
A term is matched anywhere in the text of a Japanese message, except where the first column says otherwise
(`crates/inklkunn-web/tests/catalog_checks/japanese.rs` holds the list and fails the build on a message that uses
one).

| Retired in Japanese | Say instead | Why |
|---|---|---|
| リビジョン, 改訂 | 修正版 (the numbered noun); 修正 (the act) | One rendering for a numbered revision of a proposal; 版 alone stays a page's version |
| 変更を求め | 修正を求める | 変更 is the recorded step; the reviewer's decision is the same act as asking for a revision |
| レビュー担当者 | レビュアー | Beside メンテナー; 担当者 suggests an assignment |
| 認められている, 認められています | 受け入れられている, 受け入れられています | It reads as *recognized as valid*; 受け入れ済み is the state of a proposal |
| 争われ | 異論がある (compact label: 異論あり) | Combative; 異論がある states the epistemic fact calmly |
| 決着していない | 未解決 | One of the four community statuses |
| コミュニティの状態 | コミュニティでの扱い | Two fields, two names |
| 扱いの段階 | 主張の段階 | The claim's lifecycle field |
| 支持する | 裏付ける | A source supports a claim: 裏付ける |
| 異議を唱え | 異議を示す | 異議を唱える makes the source a person |
| 出典リンク | 出典との結びつき | On a wiki リンク reads as a hyperlink, and a reference is never a link |
| 利用できるかどうか | 入手できるかどうか | The same field everywhere |
| 題名 | タイトル | The form says タイトル |
| 示されていません | 未記入 | One word for a field left unstated |
| へ戻る | に戻る | One particle for *back to* |
| 運用している人, 運用して | このサーバーの管理者; この Wiki を運営している人 | The glossary's two terms for the two kinds of person |
| 知らせてください, 伝えてください, 試してください | お知らせください; お試しください | One expression for asking the reader |
| 最初に確認 | 初めて確認 | The first-seen field |
| 直前の確認 | 前回の確認 | 直前 overstates how fresh the check is |
| 鍵の変更 | 鍵の更新作業 | 変更 is the recorded step |
| 失効時 | 廃止時 | A key is 廃止; 失効 is a token's |
| 機械 (in 機械の補助) | 自動化ツール | One rendering for the wiki service or a tool doing the work: `changes.filter_automated` says 自動化ツール, so the marks say it too |
| レビュー待ちのまま | レビュー待ちで保持されたまま | The hard term of the state, in a sentence |
| 未決の | 進行中の | 未決 is legal register |
| 見られます | 閲覧できます | Ambiguous between passive and potential |
| 何も変更されて | 何も変更して | One way to say nothing was changed |
| 改善の提案, リンターからの提案 | 改善のヒント | 提案 is a proposal |
| ぐるぐる, 輪になって | 循環 | One word for a redirect or a replacement that leads back to itself |
| 1 度 | 1 回 | One counter for *once* |
| さん | (nothing: a person is named without it) | When the person is unknown the value is だれか or ある方, and だれか さん is wrong |
| ウィキ | Wiki (Latin letters, a half-width space on each side beside Japanese text, as Cookie is: この Wiki のページ; none beside Japanese punctuation or brackets: 「Wiki」, Wiki、) | The owner's ruling of 2026-11-24: *wiki* is written in Latin letters in Japanese, in every message, in the glossary and in the Japanese parts of the docs; English stays *wiki* |
| ブラウザ (not ブラウザー) | ブラウザー | With the long vowel mark |
| 他の (not その他の) | ほかの | In hiragana; その他 stays the label of a kind |

**Typography** (the same test file holds each rule):

- A person placeholder is never followed by さん: a person is named without it everywhere.
- A placeholder next to Japanese text has a half-width space on each side (`主張 {claim} を記録します`), except
  inside 「」 (`「{title}」`). Japanese punctuation carries its own space: `（{id}）` and `{first}、{second}` stay as
  they are.
- A colon is half-width and followed by a space (`理由: {reason}`; `: 「{text}」`), or ends the message. A
  full-width colon is never used.
- Full-width parentheses （） in running text.
- A counted message is one form, written `msg(…)`: Japanese has no grammatical plural, so `plural_msg` is not used
  in `ja.rs`.

## 4. Japanese: what the reviewers are asked
## 4. Japanese: the sign-off, and what the reviewers were asked

**The sign-off.** The owner signed off the Japanese catalog on 2026-11-19 (DR-7): all the messages as of 0.3.0.
The architect's final check followed, and the dev team applied its corrections in one commit with the record:
`JA_DEF.review` is `Review::Reviewed { by: "the owner, 2026-11-19" }` (`catalog.rs`), this page's status line and
the accessibility statement say so (`about.accessibility_languages`: *reviewed by the owner of the inklkunn project on
2026-11-19 (the messages of 0.3.0); messages added later are reviewed at each release*). **From then on `Accept-Language: ja` selects
Japanese like any other language.** The catalog is compiled in and checked by the tests (every key, the same
placeholders as English, no markup, no retired term, the structural checks on every page). Messages added after
0.3.0 are written with the terms of section 1 and listed for the owner's look in each release's readiness
report; that is not a gate, and there is no other machinery.

**A preview** is what a language is before such a sign-off: it carries a label wherever it is offered
(`language.preview_choice`, `language.preview_note`), and it is chosen only by the reader, on the language page
or by the switcher in any page's footer; a browser's `Accept-Language` never selects it, so nobody is given an
unchecked translation without having asked for it. No language of this build is a preview now, and a test keeps
the rule for the next one.

What the reviewers were asked to look at first:

- **The hard terms** of section 1 (ja column marked *hard term*): 変更 for *change* and 提案 for *proposal* (two
  different things; the draft keeps them apart), レビュー待ちで保持中 for *held for review*, 受け入れ済み and
  見送り済み for *accepted* and *declined* (見送り is gentler than 却下, which the draft avoids on purpose),
  未作成のページ for *wanted page*, ビュー for *view*, and the four trust labels, which carry meaning and must not
  read as a lasting guarantee (検証済み) or as a verification that did not happen (署名して履歴に記録済み).
- **The signed line of a change** (`change.signed_by`, handoff 003 T5): Wiki サービスが {proposer} に代わって署名し、
  {acceptor} が受け入れました。 It must say that the *service* signed *for* the proposer and that a person
  *accepted*; it must never read as if a person signed. Also the people lines of a history (提案者, 受け入れた人),
  and the word 変更 for a change in a sentence that also names 提案.
- **Tone.** The polite register throughout; headings and labels are noun phrases; a refusal says what happened,
  what was not done, and what to do next.
- **Cookie** is written in Latin letters, as many Japanese sites do; クッキー is the alternative.
- **The preview sentence** (`language.preview_note`) says "a fluent reader has not checked it": 日本語に堪能な方
  follows the wording of DR-7; the reviewers may prefer a plainer phrase.

Japanese has no grammatical plural, so a counted message has one form (`"{count} 件"`); numbers group with
commas (`1,200`).

## 5. How this page is used

- **Change a message's words:** change its row in section 2 and the catalog in the same commit.
  `tests/glossary.rs` fails when a row and the catalog disagree, when a catalog message has no row, and when a
  row names a message that does not exist.
- **Add a message:** add a variant to `keys!` in `catalog.rs` (`PageNewThing => "page.new_thing"`; the
  identifier is dotted and stable), an entry to `catalog/en.rs` **and** `catalog/ja.rs` in the same order,
  `msg(…)` for a plain one or `plural_msg(…)` for a counted one, a row in section 2, and use it with
  `page.get(Key::PageNewThing)` in a template or `t.msg(Key::…).with("name", value)` for a sentence with
  placeholders. A sentence that holds a link or a name in another language takes a typed slot
  (`.link(…)`, `.in_lang(…)`): the catalog never holds markup, and `|safe` is never used on catalog output.
  `cargo test -p inklkunn-web --test catalog_checks` says what is missing, unused or malformed.
- **Add a word:** a row in section 1 first, with its reason; the catalog follows.
- **Retire a word:** a row in section 3.1; the test then finds every message that still uses it.
- **Add a language:** a table `xx.rs` with every key in the English order, a `LangDef` with
  `review: Review::Preview`, a line in `languages()`, a column in sections 1 and 2, and the reviewers' pass
  before `Review::Reviewed`.
