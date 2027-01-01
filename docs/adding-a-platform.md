# Adding a platform

A platform is one module in `libs/posting`, one card in the dashboard, and one file that plays the
platform in the tests. `bluesky.rs` is the simplest one to copy, `threads.rs` shows a token
that renews itself, and `x.rs` a sign-in.

## Before you start

Open an issue first and answer these. A platform that fails one of them won't be accepted.

- Can someone connect their **own** account without a server of ours, a review by the platform, or a
  secret inside Davandi?
- Can a text go out straight from the user's computer?
- Do the platform's rules allow an app like this? Link the page that says so.

## 1. The module

Make `libs/posting/src/platforms/yourplatform.rs` and list it in `ALL` in `platforms/mod.rs`.

- **`PLATFORM`** says its id, its name, its formats and the hosts it needs. The id never changes, because
  drafts and logins are saved under it. Start each format from `POST` and write only what differs.
- **`Publisher`** owns connection, posting and follow-up comments. Add renewal, sign-in, disconnect,
  conversations and insights only for supported operations. Bind all actions to the verified account
  and the original publication receipt. Document extra permissions separately.

The rules that keep people safe:

- Reach the network only through the `Net` you are given. It refuses every host that `PLATFORM` doesn't
  name.
- You are handed your own platform's login and nothing else. Don't read the Keychain, files or environment
  variables, and don't use another platform's module. Shared code for one company's platforms, such as
  `meta.rs`, is fine.
- Never put any part of a login in an error, a log line or an `Account`.
- Pictures and videos come as `Files`, in the order of the draft. Name how many a format takes and how large one
  may be, so that Davandi says so when one is attached. Upload all of them before the post itself. If the platform
  only gets a picture from a public address, set `fetches`, and the draft asks for one.
- An error from `post` means that nothing went out. If you can't know, say so. `Reply::refused` does it for
  you. Mark a request that can't make anything public yet with `prepares()`, so that trying again is safe.
  Right before any other request of a post, Davandi looks once more whether it may still go out. If not, that
  request ends with `Held`, and `post` passes it on at once.
- Once the post is out, `post` can't fail any more. If something that belongs to it doesn't work, such as a
  thumbnail, return `Sent` with a `note` for the user.
- A post with a picture or a video is sent on a thread of its own, so that a long upload never holds up the others.
- Never try again by yourself after a request that may have made something public.
- Offer only what really works. If comments or pictures don't, leave them out of the format.

## 2. The stand-in

Make `libs/posting/tests/platforms/yourplatform.rs`, which answers the way the platform's documents say,
and list it in `CASES` in `main.rs`. The same checks run for every platform:

- connecting publishes nothing, and shows nothing of the login
- one post goes out once, and its comments follow in order
- a dead login, a limit, an outage, a broken answer and a lost connection each end in a clear message
- a login that ends is renewed before that

Panic on a request that the real platform wouldn't know. Never test against a real account.

```sh
cargo test -p davandi-posting
```

## 3. The dashboard

In `apps/ui/src/lib`:

- `places.ts`: its name, address and icon. Add the icon to `libs/ui/src/icons`.
- `connect/YourPlatform.svelte`: the connect card, listed in `connect/index.ts`. As few steps as possible,
  each with a link to the exact page and the exact words to look for there.
- `Preview.svelte`: how a post looks there, in general lines and without copying the platform's artwork.
- `count.ts`, only if the platform counts characters in a way that isn't there yet. Add it to `Count` in
  `formats.rs` too, and add examples to `libs/posting/lengths.json`.

Add a page at `routes/yourplatform/+page.svelte` and list it in `PLACES` in `ui.test.ts`.

## 4. The pull request

Follow the [shared checks and review rules](../CONTRIBUTING.md#verify-and-review).
Link the official documentation and describe limitations. Report what was simulated and
what remains unverified. Never submit real credentials or identifiers.
