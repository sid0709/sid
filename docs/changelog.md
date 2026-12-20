# Writing the changelog

`changelog.json`, at the root of this repository, is Sid's release notes: what changed in each released version of Sid for the Mac, written for the people who use it. Each release publishes it on <https://helpmesid.com/changelog/> and in the "What's new" section of the home page.

People write it, or an AI agent that a person asks. Nothing makes it from commits, and nothing fills it in later: `packaging/release-mac.sh` stops when the top entry is not the version it is releasing. The history starts at 2.0.0; the notes of 1.x were not carried over.

Three files hold the rules, and a change to the rules changes all three:

- this page: what to write and how;
- [`packaging/changelog.schema.json`](../packaging/changelog.schema.json): the shape, for editors and agents (`changelog.json` points at it with `$schema`, so an editor checks and completes it as you type);
- [`packaging/changelog.py`](../packaging/changelog.py): the check that a release runs.

## For AI agents: the rules in short

1. Read this whole page before you write an entry.
2. Edit `changelog.json` only. Keep its layout: 2-space indents, keys in the order of the example below, a newline at the end.
3. Add the release being prepared as the **first** item of `releases`. Do not touch the entries of versions already released unless a person asks you to correct one.
4. Write `version`, an optional `summary` and `changes`. **Never write `date`**: the release tool adds it.
5. Write only what is true of the code being released. Find it in the commits since the last release (`git describe --tags --abbrev=0 --match 'v*'` names the last release tag; `git log <that tag>..HEAD` lists what came after it) and in the code. Do not invent features, numbers, dates or names. When you cannot tell what a change does for the person using Sid, ask the person.
6. Run `python3 packaging/changelog.py check` and fix everything it lists. Before a release run `python3 packaging/changelog.py check --release <version>`, too.

## When to write it

- **In the pull request that prepares a release.** It sets the version to the one being released (`AGENTS.md`, "Versioning on commit": `Cargo.toml` and `Cargo.lock`, Android, iOS) and adds that version's entry at the top, in the same change. Then it merges into `main`, and `packaging/release-mac.sh` releases it.
- **The entry follows the version.** Every product commit raises the version. If more product commits reach `main` after that pull request, `Cargo.toml` moves on. Then change the entry's `version` to the new one, add what the new commits changed, and merge that before releasing. `release-mac.sh --check` says when the two disagree.
- **One entry per release.** A version that was never released gets no entry of its own: what it changed goes into the entry of the release that ships it. The check refuses an entry below the top that has no `vX.Y.Z` tag.
- **Released entries are history.** Correct a mistake in one (a wrong word, a broken link), but do not rewrite it. To publish a correction without a new release, merge it into `main` and run `packaging/release-mac.sh --changelog-only`.
- A commit that changes only `changelog.json` is a docs change: it raises no version.

## The file

```json
{
  "$schema": "./packaging/changelog.schema.json",
  "releases": [
    {
      "version": "2.1.0",
      "summary": "Pinned tabs, and an agent that waits for pages to settle.",
      "changes": [
        {
          "kind": "new",
          "area": "tabs",
          "title": "Tabs can be pinned in the vertical tab strip",
          "body": "Right-click a tab and choose **Pin**. A pinned tab stays at the top of the strip and comes back after a restart."
        },
        {
          "kind": "fix",
          "area": "account",
          "title": "Signing in reaches the account server again"
        }
      ]
    }
  ]
}
```

That is an example of the shape, not Sid's real notes: never copy its words into `changelog.json`.

### Fields

| Field | Required | What it is |
|---|---|---|
| `releases` | yes | The releases, **newest first**. An empty list is valid until the first release. |
| `version` | yes | The version exactly as in `Cargo.toml`: three numbers, no `v` (`"2.1.0"`). Each version appears once. |
| `summary` | no | One or two sentences about the release as a whole, at most 400 characters. Markdown (below). Shown under the version's heading. Leave it out rather than repeat the first change. |
| `changes` | yes | At least one change, most important first. |
| `kind` | yes | `new`, `improved` or `fix` (below). |
| `area` | no | Where in Sid, as a short lowercase noun of at most 32 characters, in plain text: `agent`, `tabs`, `address bar`, `bookmarks`, `history`, `downloads`, `sync`, `account`, `passwords`, `privacy`, `extensions`, `settings`, `updates`. Reuse the area an earlier entry used for the same place. |
| `title` | yes | One line of plain text, at most 120 characters (aim for under 70). Markdown is not rendered in titles: no `**`, backticks or links. |
| `body` | no | A few sentences or a short list, at most 1500 characters. Markdown (below). Leave it out when the title says everything. |

`date` does not exist in this file. `release-mac.sh` writes each entry's date from its release tag into the copy it publishes.

### Kinds

Pick the one the person using Sid notices:

- **`new`**: something Sid could not do before. A feature, a setting, a page, a shortcut.
- **`improved`**: something that already existed and now works or looks better. Faster, clearer, fewer steps, better defaults.
- **`fix`**: something that was broken and now works as it should.

A new feature that also fixes something is `new`. A fix that only a developer could notice (a refactor, a test, a build change) does not belong in the changelog at all.

### Markdown in `summary` and `body`

The website draws these elements and nothing else:

- paragraphs, separated by one blank line (in JSON: `\n\n`);
- lists: lines that start with `- `, or with `1. `, `2. ` and so on;
- `**bold**`, used for the labels of buttons, menus and settings, as Sid shows them: `**Settings > Sid Account**`;
- `*italic*`, rarely;
- `` `code` ``, only for what a person types, such as an address (`sid://settings`);
- links, `[text](https://…)`, to pages people can open: helpmesid.com or public documentation. Links start with `https://`.

Not allowed, and refused by the check: headings, HTML (`<b>`, `<br>`, `<https://…>`), images, code blocks, block quotes, tables, horizontal rules and reference-style links.

## How to write a good entry

**Write for the person using Sid, not for its developers.** Say what they can do now, what works better, or what works again, and where to find it.

- Titles start with the thing that changed and say what it does now: "Tabs can be pinned in the vertical tab strip", "The agent asks before it submits a form", "Downloads resume after a restart". Use sentence case and no full stop at the end.
- A fix says what works again, not that a bug was fixed: "Signing in reaches the account server again", not "Fixed sign-in bug".
- Bodies are short: what changed, where it is (**Settings > Privacy > Clear browsing data**), and what to do if anything. Use the present tense.
- Keep internals out: no file, function or crate names, commit hashes, pull request numbers, branch names, tests, CI or build details.
- Keep secrets and private things out: no keys, tokens, passwords, server addresses other than helpmesid.com, personal data or people's names. The repository is public, and so is the website.
- Group small things. Ten small fixes are one `fix` item, such as "Smaller fixes", with a list in its body, not ten items.
- Write in plain English: the website is in English.

## Check it

```sh
python3 packaging/changelog.py check                    # is the file well formed?
python3 packaging/changelog.py check --release 2.1.0    # ...and ready to release 2.1.0?
```

Each problem names its place, for example `releases[0].changes[2].title: plain text only, markdown is not rendered here`, so it can be fixed in place. The tests in `packaging/tests/test_changelog.py` hold an example of every rule.

## What a release does with it

`packaging/release-mac.sh` ([release.md](release.md)):

1. checks `changelog.json` with `--release <the version in Cargo.toml>`: the top entry is that version, and every entry below it is a released version;
2. tags the release (`vX.Y.Z`), then builds, signs and notarizes the app;
3. writes the published copy (`python3 packaging/changelog.py publish`): the same entries, each with the date of its release tag;
4. copies it to sid-server's `web/content/changelog.json`, which sid-server commits and pushes to `main`; its deploy then puts the page on the website.

The website draws exactly what the published copy holds, in its order; it adds nothing and drops nothing but disallowed markdown.
