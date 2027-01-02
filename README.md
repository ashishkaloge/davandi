<img src="apps/ui/static/icon.svg" width="72" alt="">

# Davandi

**Let AI take care of social media.**

Davandi is a free, open source social media scheduler that runs on your own Mac. Claude, Codex or another AI agent
writes your posts, you say yes, and Davandi sends them at the time you chose to LinkedIn, Threads, Bluesky, X, Facebook
Pages, Instagram and YouTube. There's no subscription, no account with us and no server to run. It also keeps your
GitHub and YouTube numbers in one place, for you and your agents.

[Install Davandi with Homebrew](#start) or [build it from source](#build-from-source). The
[website](https://ashishkaloge.github.io/davandi/) shows how it works.

![Davandi's Approve page. Claude wrote five posts for LinkedIn, Threads, Bluesky and Facebook, each with its account and time, and they wait for a yes.](docs/approve.webp)

GitHub shows who viewed and cloned your repos, but only for the last 14 days. Davandi reads those
numbers every hour, keeps them in one file on your computer, and shows them on a dashboard, with your
YouTube channel beside them if you connect it. Claude and Codex can read the same numbers.

*Davandi (दवंडी) is the public announcement once made by beating a drum through the village. The icon is
that drum: small, brass and narrow at the waist, played with one thin stick.*

- **What it tracks:** views, clones, where visitors came from, stars, forks, commits, issues and
  releases, for every repo you own and choose. On YouTube: views, watch time, subscribers, likes,
  comments, your videos and where viewers came from.
- **What it posts:** text on LinkedIn, Threads, X, Bluesky and a Facebook Page, with up to three comments of your own
  after it. LinkedIn, Bluesky and Facebook take up to four pictures from your computer, each with a description for
  people who can't see it. Threads and Instagram get a picture from a public address. Reels for Instagram and
  Facebook, and videos and Shorts for YouTube, go up from your computer. On X it posts text only, and on LinkedIn,
  Threads and Bluesky no video yet. GitHub supports drafts and previews only.
- **There is no server of ours.** You connect your own accounts, and your posts go from your computer straight to
  each platform.
- **Reading and posting are separate.** The part that reads GitHub and YouTube has no code that can
  change anything there, and a key with only the permissions below can't either. Uploading to YouTube has a sign-in of its own.
- **It stays with you.** Your history stays on your computer. Your key and your sign-ins are kept there too, and each
  one goes only to the platform it belongs to. The [privacy policy](https://ashishkaloge.github.io/davandi/privacy/) lists
  what Davandi keeps and sends, and how to delete it.

## How it compares

| | Davandi | Buffer, free plan | Postiz on your server |
| --- | --- | --- | --- |
| Price | Free | Free for 3 channels | Free, and you pay for the server |
| Runs on | Your Mac | Buffer's servers | Docker with PostgreSQL, Redis and Temporal |
| When a post is due | Your Mac has to be awake | Your computer can be off | Your server has to be on |
| Networks | 7 | Those 7, and others such as Pinterest and TikTok | 34 by its own count |
| AI agents | Local MCP server, and their posts wait for your yes | Hosted MCP server | MCP server on your server |

The facts are from each maker's own pages, read on 1 January 2027. The website says in full when the other one is the
better choice: [Davandi and Buffer](https://ashishkaloge.github.io/davandi/buffer-alternative/) and
[Davandi and Postiz](https://ashishkaloge.github.io/davandi/postiz-alternative/).

## Start

On an Apple silicon or Intel Mac with [Homebrew](https://brew.sh/), run these two lines in Terminal.
The first installs Davandi from [GitHub Releases](https://github.com/ashishkaloge/davandi/releases). The second starts it.

```sh
brew install ashishkaloge/tap/davandi
davandi
```

The dashboard opens at <http://localhost:4747>, on the page where you write. Its last cards connect Claude and Codex, and **Overview** has the other agents. GitHub and YouTube each have their own reports and connections.

Leave Terminal open while Davandi runs. Press Ctrl+C to stop it and type `davandi` to start it again.

### Build from source

If you prefer to build Davandi yourself, you need an up-to-date [Rust](https://rustup.rs), an up-to-date
[Node](https://nodejs.org) 22, 24 or 26, and Apple's command line tools (`xcode-select --install`) on a Mac.

```sh
git clone https://github.com/ashishkaloge/davandi.git davandi-source
cd davandi-source
npm ci
npm run release
./target/release/davandi
```

The program is the one file `target/release/davandi`. Copy it to a folder on your PATH, and `davandi` starts it from
anywhere, as in the examples below.

On Linux, Davandi can show your GitHub numbers and keep drafts. It can't save a sign-in there yet, so YouTube and
posting need a Mac. Windows isn't supported yet.

### The key

The GitHub page has a button that opens GitHub's form for a fine-grained key with the name, the end
date and these permissions already filled in, each **Read-only**:

- **Administration**, which GitHub requires for [views, clones and visitor sources](https://docs.github.com/en/rest/metrics/traffic)
- **Contents**, for commits and releases
- **Issues**

You choose which repos the key covers. Contents also lets a key read the code itself. Davandi never
asks for code, but leave out any repo you'd rather not include.

GitHub adds Metadata by itself, which covers stars and forks. Classic keys are refused, because
they could also change your repos. A fine-grained key covers one owner, so repos that belong to an
organization aren't included.

On a Mac the key is kept in the Keychain. On Linux, set `DAVANDI_GITHUB_KEY` instead.

### YouTube

YouTube lets an app keep your channel's history only if you sign in, so Davandi reads it through a
small Google app of your own. The YouTube page has the links for each step:

1. Make the app on Google's page for personal use, with the Google account that has your channel. Choose
   **Desktop app**, accept Google's terms if you agree to them, and press **Download JSON**. Google offers that
   file only once, so keep it.
2. In the same project, enable the **YouTube Data API** and the **YouTube Analytics API**.
3. Choose the file in Davandi, and sign in with the same Google account.

A personal Google app works only for the account that made it, and that can't be changed later. The
sign-in only allows reading, and lives in the Keychain. You need the downloaded file again if you disconnect.
[Uploading videos](#upload-to-youtube) needs one more sign-in with the same app.

Davandi follows [YouTube's developer policies](https://developers.google.com/youtube/terms/developer-policies),
which is why some things look different from GitHub:

- It shows YouTube's own totals. It never adds them to GitHub's, and works out no trends from them.
- **Disconnect** gives the access back to Google and deletes every YouTube number Davandi saved. When
  you connect again, it reads them back from YouTube, which keeps every day since the channel began.
  Google ends everything the app may do at once, so uploads with the same app need a new sign-in too.
- If Google ends the sign-in, Davandi says so, and deletes the numbers after 30 days unless you sign in
  again.

[YouTube's Terms of Service](https://www.youtube.com/t/terms) and
[Google's Privacy Policy](https://policies.google.com/privacy) apply.

### Posts

Choose an account in Create, then **Add platforms** before typing to share the text, comments and pictures.
**Customise separately** stops sharing. Adding platforms after writing copies the current draft once.
Paste or drop a picture anywhere on the draft. One that is too big for a platform goes there as a smaller copy.
Reopened drafts are independent. Review each account, then schedule selected destinations together
or give them different times. If a save fails, your edits stay open for retry or discard.

Search in **Create** to find text, comments, titles and topics, including published posts.
Every destination shows its own outcome. **Reuse post** turns one version into up to 12
independent drafts, including copies across accounts on the same platform. Each needs fresh
review. **Snippets** saves frequently used text per destination. **Recent** offers up to
24 compatible attachments from recent posts. A platform without a connected account shows
**Copy text**, for posting from Buffer or by hand. A thread can also be copied part by part.
Copying sends nothing.

If you post for more than one brand, write each account's brand in **Settings → Posting → Brands**.
Then choose it once under **Posting as** in Create. Davandi picks that brand's accounts and says when
a post would go out from another brand's. Agents see the brands of the accounts they may use.

In **Settings → Posting → Posting times**, save preferred local times for each account.
**Use next slot** fills the next free time in Create, skipping waiting and scheduled posts
shown for that account. It never approves, sends or repeats a post.

In **Schedule → Plan drafts**, select drafts in order. Davandi suggests free times, skipping
occupied slots and ambiguous clock changes. Check the accounts, text, media, follow-ups and
times before confirming. A changed draft or a newly occupied slot cancels the entire proposal.
Duplicate hints compare text on the same account, including upcoming posts and recent history
from the past 30 days. They are a reminder to check the original before publishing.

**Settings → Posting** shows saved connection status, queue counts and profile limits.
You can pause one destination or all publishing. Pausing also blocks replies and likes. A
request already in progress can finish. Times missed during a pause need your review after
resume. Future approved slots stay scheduled. Resuming globally preserves individual pauses.

Schedule offers Month, Week and List. Drag a waiting or scheduled post to another day or use
its clock button to change the date and time. Check the account, text and new time, then
approve the move. Cancelling leaves the original alone. Filtering the calendar by account
limits approval to that account across all dates. Delivery issues remain visible for all accounts.

- Davandi sends from your computer, so it has to be awake and running at that time. A post more than 10
  minutes late is marked as missed, and you decide what happens to it.
- Editing an approved post or switching its account requires fresh approval. Older connections need
  to be verified again. Review any previously scheduled posts before they go out.
- If a post went out and something that belongs to it didn't, such as a comment or a thumbnail, Davandi says what
  is missing and links to the post. If the result is unknown, check the platform before trying again. Davandi
  never repeats a request that may have published by itself.
- A post by an agent waits for your yes, in the chat or in Davandi. [How far you can rely on a yes in the chat](#connect-agents)
  is explained below. Schedule has a page to read all waiting posts in full and approve them with one press.
- Pictures and videos are copied into a `media` folder beside the history file. One that no post uses is
  deleted when Davandi starts, once it's a day old.
- Bluesky publishes a picture's file as it gets it. So Davandi first takes out what a camera writes into it,
  such as the place and the time.

### Your posts as files

Every post is also a file in `~/Davandi/posts`, in a folder for its platform and its day:

```
~/Davandi/posts/
  x/2026-12-28/0930-tidepool-1-4.json
  linkedin/drafts/hiring.json
  media/chart.png
```

A file holds the text, the comments and the time, and Davandi adds a `status` with where and when you approved
it, the link once it's out, or why it isn't. The database is what Davandi sends from, and the files are your own
copy of it.

- You, Claude or Codex can also write a file there. Davandi picks it up within a few seconds, and the post waits
  for your yes. Nothing in a file can approve it.
- If the text, the comments or the time of an approved post change in its file, it asks for your yes again.
- Deleting a file takes the post off the schedule and keeps its text in Davandi as a draft.
- A picture or a video has to be in the `media` folder there, and `alt` says what a picture shows. Davandi never
  follows a link out of the folder. A second picture or a thumbnail is added in Davandi, and the file then says so.
- A YouTube file also has a `title`, `visibility` (`private`, `unlisted` or `public`) and `made_for_kids`
  (`true` or `false`). Without them the video waits.
- A file it can't read is named under Settings, Posting, with the reason.

### Connect a platform for posting

Each platform's page has a card with these steps and the links for them. You accept each platform's own
terms when you make an app there. The logins are kept in the Keychain, so for now this works only on a Mac.

| Platform | What you do | How long it lasts |
| --- | --- | --- |
| Bluesky | Make an app password and paste it with your handle. Accounts on a server other than Bluesky's own don't work yet. | Until you take it back |
| Facebook Page | Make a Meta app and publish it, make a token, extend it and paste it | Until you change your password. Facebook can also end it after 90 days without a post. |
| Instagram | Assign your app and Instagram account to a system user in your business portfolio. Paste its token with the account's name | 60 days, or until revoked if you chose Never |
| LinkedIn | Choose a personal profile or a company Page. Follow the connection card to request access and generate a token | 60 days. Then you make a new token, which is one step. |
| Threads | Make a Meta app, add a permission, make yourself a Threads tester, make a token and paste it | Davandi renews it, if it runs at least once in 60 days |
| X | Make an app, add credits, set it to Native App with Davandi's callback address, paste its Client ID and sign in | It renews itself |
| YouTube | Make a Google app or use the one that reads your numbers, and sign in once for uploads | It renews itself. Google ends it after 7 days while the app's status is Testing. |

- **X costs money.** X charges your own app for each post, and much more for one with a link. See
  [its prices](https://docs.x.com/x-api/getting-started/pricing).
- With no account connected, **Copy text** copies the draft and any follow-ups to your clipboard for
  Buffer or another tool. It does not connect Buffer, send a post or mark it published.
- **Threads** accepts one topic and a public HTTPS image link. Use a stable URL without credentials or
  query parameters. [Threads fetches the image](https://developers.facebook.com/documentation/threads/posts)
  when it publishes. Approval covers the URL, so use an image whose contents will stay the same.
  From 22 March 2027 [Meta lets apps work only with public profiles](https://developers.facebook.com/documentation/threads/changelog)
  of people aged 18 or over.
- **Read LinkedIn's rules before you connect.** [Its API terms](https://www.linkedin.com/legal/l/api-terms-of-use)
  say that you may not use the API to "automate posting on the LinkedIn Services". They don't say whether a post that
  you read and approved counts. LinkedIn can also [schedule a post itself](https://www.linkedin.com/help/linkedin/answer/a1347212).
- A LinkedIn company Page has its own account, separate from your profile. Davandi checks administrator
  access to that Page. [LinkedIn reviews access](https://learn.microsoft.com/en-us/linkedin/marketing/community-management/community-management-overview)
  to Page publishing, comment management and analytics. An existing token may need additional permissions.
- **LinkedIn's documents contradict each other on comments.** If yours aren't allowed, the post still goes
  out, and Davandi says that the comment didn't. The same can happen on X, which
  [limits the replies an app can make](https://docs.x.com/changelog) and doesn't say if your own post counts.

### Connect a LinkedIn profile and Pages

1. For your **personal profile**, [create a LinkedIn app](https://www.linkedin.com/developers/apps/new) and request **Sign In with LinkedIn using OpenID Connect** and **[Share on LinkedIn](https://learn.microsoft.com/en-us/linkedin/consumer/integrations/self-serve/share-on-linkedin)** under Products. The Page associated with the developer app doesn't determine who publishes.
2. In the [token generator](https://www.linkedin.com/developers/tools/oauth/token-generator), choose that app and select `openid`, `profile` and `w_member_social`. In Davandi choose **LinkedIn → Personal profile**, paste the access token and click **Connect**. Never put a token or client secret in a chat, screenshot or issue.
3. For **company Pages**, start a separate developer app with no other products. Check [LinkedIn's organisation and verification requirements](https://learn.microsoft.com/en-us/linkedin/marketing/community-management-app-review) before requesting **Community Management API** development access. Approval is separate from the profile setup.
4. Once approved, generate a token with `rw_organization_admin` and `w_organization_social`. Choose **Add account → Company Page**, enter the numeric Page ID from its admin URL and connect. Repeat for each Page you administer. Check each destination in Create without scheduling or sending. A successful connection confirms identity or Page access. Publishing, inbox and analytics depend on the permissions granted.

### Connect a Facebook Page

1. In [your Meta apps](https://developers.facebook.com/apps/), press **Create App** and choose **Manage everything on your Page**. You can skip the business portfolio.
2. In that use case, add `pages_manage_posts`, `pages_read_engagement`, `pages_manage_engagement` and `pages_read_user_content`.
3. Under **App settings → Basic**, add an icon, a category and the addresses for privacy and data deletion. Both can lead to one public page of your own that says what the app does with data and how to have it deleted. Then press **Publish**. Until then, people without an app role may not see the posts.
4. In the [Graph API Explorer](https://developers.facebook.com/tools/explorer/), choose the app and **User Token**, add the same permissions with `pages_show_list` and `business_management`, press **Generate Access Token** and tick your Page.
5. Press the **i** beside the token, then **Open in Access Token Tool** and **Extend Access Token**. Paste the new token in Davandi, with the Page's name if it covers several. The next Page needs only steps 4 and 5.

- This uses [Facebook's interface for Pages](https://developers.facebook.com/documentation/pages-api/posts). Facebook lets no app post to a personal profile.
- Davandi keeps the Page's own token and forgets yours. Disconnecting deletes it here. To end it on Facebook too, remove the app under **Settings → Business integrations**.
- A link in a post without pictures becomes a card. Facebook can limit how many posts with a link a Page may publish in a month.
- A reel is an upright or wide MP4 of 3 to 90 seconds.
- Comments and numbers from Facebook aren't read yet.

### Connect Instagram

1. The account has to be public, a Business or Creator account, and in your [Meta business portfolio](https://business.facebook.com) under **Settings → Accounts → Instagram accounts**.
2. In [your Meta apps](https://developers.facebook.com/apps/), press **Create App** and choose **Manage messaging & content on Instagram** and that portfolio. Keep it separate from the app for your Page. [Meta requires a verified business before you can publish the Instagram app](https://developers.facebook.com/documentation/instagram-platform/create-an-instagram-app).
3. Under **Use cases → Customize → Permissions and features**, add `instagram_basic`, `instagram_content_publish` and `instagram_manage_comments`.
4. Under **App roles**, add the account as an **Instagram Tester**. Accept it on Instagram's website under **Tester Invites**.
5. In [Business settings](https://business.facebook.com/settings), open **Users → System users**. Choose the system user for Davandi in this portfolio. If there isn't one, press **Add** and choose **Employee** access. Under **Assign assets**, check that it has both the Meta app and the Instagram account.
6. Beside it, press **Generate token**. Choose the app and tick only the three permissions of step 3. [Meta recommends a 60-day token](https://developers.facebook.com/docs/business-management-apis/system-users/install-apps-and-generate-tokens/). Some portfolios also offer **Never**. In Davandi type the account's name, paste the token and press **Connect**. For an expiring token, use **Connect again** with a fresh token before it expires.

For another account in the same portfolio, follow steps 1, 4, 5 and 6 with the same system user. For a different portfolio, follow all six steps there. If you used a different login method before, check the app, permissions and assignments before generating a new token.

- **A picture needs a public address.** [Instagram gets it from there](https://developers.facebook.com/documentation/instagram-platform/content-publishing) and takes only JPEG. The address has to open the file itself, without a redirect, so a GitHub release link doesn't work. The picture can have up to 8 MB and be from 4:5 upright to 1.91:1 wide. An upright photo from a phone is taller, so crop it first.
- A reel goes up from your computer. An upright MP4 with H.264 and AAC works, up to 300 MB.
- After your first approved post, check it while signed out. If you can't see it, check the signed-in account and the app's publication status. Don't send the post again just because it isn't visible. Publishing the app requires a verified business and a public page about data, as [for Facebook](#connect-a-facebook-page).
- Stories and posts with several pictures aren't offered. Comments and numbers from Instagram aren't read yet.

### Upload to YouTube

1. On the YouTube page press **Connect a channel**. Davandi uses the app that reads your numbers, or asks for the file of a new one. Uploads need only the **YouTube Data API**.
2. Sign in with the Google account that made the app, choose the channel and leave both boxes ticked. Google can refuse a channel that belongs to a [Brand Account](https://support.google.com/accounts/answer/7001996), because a personal app works for one person only.
3. In Create, add the video, a title and a description. Then choose who can see it and whether it's made for children. YouTube asks for both, and Davandi doesn't choose for you.

- The sign-in can upload videos and see which channel it is. It can't change or delete one. So Davandi doesn't comment on YouTube, because Google's permission for comments could also delete your videos. Put links in the description.
- Make the first upload unlisted, and look at it on YouTube.
- YouTube takes videos over 15 minutes, and a thumbnail of your own, only from a [channel with a verified phone number](https://support.google.com/youtube/answer/171664). If it refuses the thumbnail, the video is still up, and Davandi says so.
- A video can have up to 1 GB. Its upload starts at the time you chose, so a long one is public some minutes later. Your
  other posts go out on time meanwhile.

When changing schedulers, check the old queue, preserve any history you need and count this week's earlier activity, including follow-up comments, under **Outside Davandi** where missing. Check for duplicates before scheduling anything.

### Inbox and Analytics

Filter by platform or account on either page. GitHub and YouTube use your existing read-only
connections. For Threads, LinkedIn, Bluesky and X, choose a post that Davandi published and saved
with a provider receipt. Posts sent through Buffer or another service are not imported.

[See an example of Analytics](docs/analytics.webp) and [Inbox on a narrow screen](docs/inbox.webp). Every picture here uses made-up accounts.

**Analytics** opens saved data. Each social account shows the latest known counts for checked
posts in the dashboard list. Missing counts stay unknown. Choose a post to check its numbers.
Davandi keeps the latest reading and the first readings taken 24–48 hours and 7–8 days after
publication. Use Update numbers during each window or request a supported check through MCP.
Use **Compare posts** to rank saved posts within each account by metric and publication dates
in UTC, see coverage and compare matched readings. Download a CSV for the selection. Treat any suggested
follow-up as an experiment.
GitHub and YouTube show separate reports. Filter to either source to see daily views.

**Inbox** reads comments on demand. Incoming comments stay in the open view. Review the exact
account, comment and text before sending a reply or liking a LinkedIn comment. Davandi checks
the comment again and records one attempt. A missing receipt blocks an automatic repeat.

| Platform | What Inbox checks |
| --- | --- |
| Threads | Replies on the selected post. Open conversations longer than ten pages on Threads. |
| LinkedIn | Up to 25 comments plus up to 25 replies in each of the first five conversations. |
| Bluesky | Two levels of visible replies. Reply where the author allows it. |
| X | Up to ten direct replies from the past seven days. Respond on X. |
| GitHub | The latest 25 issue and pull request conversation comments on a synced repository you own. Inline reviews are separate. Respond on GitHub. |
| YouTube | The latest 25 top-level comments on a video from your latest sync. Respond on YouTube. |

**X uses your own developer credits.** Each new lookup requires confirmation in the dashboard.
Check [current X prices](https://docs.x.com/x-api/getting-started/pricing) before continuing.
There are no automatic X checks. MCP can request fresh post metrics and comments on Threads,
LinkedIn and Bluesky only, for accounts that you assigned to that agent. No extra timer, permission or login item is needed.

### Keep it running

GitHub forgets after 14 days, so Davandi has to run at least once in every 14. To run it in the
background and have it start by itself at login (stop any copy you started by hand first):

```sh
davandi autostart on
```

`davandi autostart off` undoes that. After replacing the program with a newer one, run
`davandi autostart on` again.

### Update Davandi

Once a day Davandi asks GitHub for the number of its newest release, and again after an hour if GitHub couldn't be reached. If that is newer than yours, the dashboard says so, and
any connected agent mentions it once in a chat and asks if you want to update. Nothing updates by itself, and an agent needs
your yes first.

If you started Davandi in Terminal, press Ctrl+C to stop it before updating.

If you installed Davandi with Homebrew, run

```sh
brew upgrade ashishkaloge/tap/davandi
```

If you built Davandi yourself, **Settings → General** shows an update command when it recognises the source folder. Review it first.
It builds the latest `main`, which can include changes made after the release. If you copied the program elsewhere, find
the original Davandi checkout and verify its origin and branch before building. Copy the new program back to the same place.

Restart with your usual command, port and data folder. For a regular Homebrew install, type `davandi`.
If an agent started it in the background, quit that dashboard before starting it again. If it starts at login,
run `davandi autostart on` again to restart the background copy and update the login item.

After an update, start Davandi yourself and check your connected accounts before relying on scheduled posts.
When you type `davandi` in Terminal after an update or a rebuild, it checks your saved sign-ins.
This works even if the version number stayed the same. macOS may ask separately for each sign-in
it blocked. If you decline one, Davandi continues checking the others.
If you requested the update and recognise Davandi and the sign-in, choose **Always Allow** to let
Davandi keep using it. Enter your Mac password only in the macOS Keychain dialog. Deny unexpected requests.

Background starts stay quiet. To try again later, use **Settings → General → Review access** for that
account. Posting and your agent’s account health report flag blocked sign-ins until access is restored. You can keep writing drafts, but scheduled posts for the account may miss their time.
Check for missed posts afterwards. Davandi does not resend them automatically.

If an agent points to an old
version in Homebrew's Cellar, update its program path to the one shown by `which davandi`. Start a fresh chat.
`davandi skills install` also brings a writing skill that you never changed up to date.

The request goes to `api.github.com` without your key and holds nothing about you or your posts. GitHub sees your IP address, as
with any visit. You can skip one version, or switch the check off in **Settings → General**.

## Connect agents

**You control account setup.** Ask your agent to guide you through creating a business
account, setting up a developer app or connecting an existing Page. You complete every step
yourself, including forms, verification, authorisation and any billing decision. The agent must
never automate these actions, even if asked. If stuck, describe the screen or share a cropped
screenshot with all personal information, links and credentials hidden. Never share a sign-in
screen, token, verification code or QR code.

`get_setup_guide` gives instructions without starting the dashboard or reading your data.
It cannot create, connect or change accounts. The MCP server exposes no such tool. An agent
with independent browser or shell access still needs to follow these rules outside MCP.

```sh
claude mcp add --scope user davandi -- "$(which davandi)" mcp --agent claude --start-on-use 4747
codex mcp add davandi -- "$(which davandi)" mcp --agent codex --start-on-use 4747
gemini mcp add -s user davandi "$(which davandi)" -- mcp --agent gemini --start-on-use 4747
copilot mcp add davandi -- "$(which davandi)" mcp --agent copilot --start-on-use 4747
grok mcp add davandi -- "$(which davandi)" mcp --agent grok --start-on-use 4747
agy mcp add davandi -- "$(which davandi)" mcp --agent antigravity --start-on-use 4747
opencode mcp add davandi --global -- "$(which davandi)" mcp --agent opencode --start-on-use 4747
```

Run only the lines for the agents you use. Cursor has a button instead, in **Settings → MCP**. Open Davandi once to set up its
data. **Overview** and **Settings → MCP** have these lines with the right port and data folder for your installation, and the
bottom of **Create** has the first two. If Davandi cannot read the program path, wait for the dashboard to reconnect
before copying a command. With `--start-on-use PORT`, a posting or reporting tool starts the
dashboard quietly if needed. Opening the agent or listing tools does nothing. Multiple agents
reuse the same dashboard. It keeps running after the chat closes, until you stop it or shut down.
The normal scheduler resumes previously approved work. No approval is granted by starting the app.

**Open in Claude** and **Open in Codex** at the top of Create open the desktop app with a short prompt already typed. You
read it and send it yourself. The buttons need that app, and the agent needs the line above once.

For manual startup, omit `--start-on-use` and its port. A local agent with shell access can also
run `davandi --port 4747 start` using the same executable and environment. The command checks that
the dashboard is ready. Neither option adds a login item or starts a powered-off computer.

Other local MCP clients can start
the same program over stdio with `mcp --agent` and a profile name of your choice.
The host application must support MCP tools. A model on its own cannot start a client.

On a platform page, choose **Add account** for a second login. In **Settings → Posting**, turn on **Assign
accounts by agent**, choose each profile's accounts and save them together. For example, give one X account
to Codex and another to Antigravity, and assign Threads to Claude. Profiles with no assignment get no posting
accounts. Leave the switch off for shared accounts. With two accounts on one platform, choose the account
explicitly and use separate posts for each. A single profile can have several accounts on the same platform. A login change never redirects an existing approval.

The profile is a local routing choice. Anyone who can run commands as your Mac user can choose a profile.
Keep account sign-in in Davandi. Daily posting work can stay in your MCP client.
Keep Davandi running and your Mac awake for delivery.

Then ask something like "How did my repos do this week?" or "Write a LinkedIn post about my latest
release and plan it for tomorrow at 9." The connection never sees your GitHub key or your Google
sign-in. Drafts and stored GitHub and YouTube numbers work offline. The three social tools require a running Davandi instance, a named profile and an assigned account.

**Approving.** The agent shows you the posts. Say yes in that chat and it schedules or sends them, or approve
them in Davandi. Either is enough, for one post or for a month of them. Davandi keeps where, when and in which
words you approved each one. If the text, the account, the platform or the time changes afterwards, it needs a new yes.

A yes in the chat is what the agent reports, and Davandi can't check it. If you'd rather not rely on that, turn on
**Approve every post in Davandi** under Settings, Posting. A program that runs as you can always reach
Davandi's own files, so this keeps an honest agent from posting too early. It isn't a wall against a hostile one.

Your agent can ask to change the daily limit, or its own accounts, weekly limit and permission to reply, and does it after your yes.
Davandi refuses agent changes that would send a scheduled post back for review or put it over a weekly limit.
Switching between shared and assigned accounts in Settings puts scheduled posts approved in chat back in review,
even if the client name matches the profile. Your agent can't switch off **Approve every post in Davandi**, and while
that is on you change these settings yourself.

The default agent limit is five posts per day. Each platform counts, so one text for three platforms is three posts. Your
own posts don't count. A profile can also have a weekly limit shared across
its assigned accounts, Monday to Sunday in the Mac's local time. Scheduled posts, follow-up comments,
attempts including uncertain sends, replies and likes count. The limit applies to those accounts even
when another profile or the dashboard uses them. For work done elsewhere, open **Settings → Posting**, choose the profile and a date
in the week and enter the total in **Outside Davandi**. Include manual and Buffer activity,
pending reservations and uncertain attempts once. Correct the total as reservations change.
For overlapping limits, include the activity for each affected profile. Davandi cannot read
Buffer or detect unreported activity. It checks the combined count again before sending.

Replies and likes from MCP start off disabled. Enable them per profile only if you trust that client to
obtain explicit approval, or say yes when the agent asks. Approve every post in Davandi blocks engagement writes through MCP too.
LinkedIn comment text and author names stay out of MCP. Check those comments in the dashboard.

**The rules are in the connection**, so they hold whatever a skill says. Davandi also has an official writing skill. It
covers tone, formats and planning, and is yours to change. Claude and Codex offer it once in a chat about posts when they
don't have it, and add it only after your yes. After a no they don't ask again. You can add it yourself at any time:

```sh
davandi skills install
```

It puts one `SKILL.md` in `~/.claude/skills/davandi` and `~/.agents/skills/davandi`. Installing again never replaces
one that you changed. `davandi skills reset` brings the original back and keeps yours beside it as `SKILL.mine.md`.

| Tool | What it returns |
| --- | --- |
| `get_setup_guide` | Manual instructions for account creation, permissions and connection. Name the platform, such as `instagram`, `linkedin` for a profile or `linkedin_page` for a Page. No account actions. |
| `get_overview` | This week across all repos, with weekly history |
| `get_repo` | One repo in detail |
| `get_daily_traffic` | Views and clones per day, for as long as they've been saved |
| `get_activity` | Stars, forks, commits, issues and releases |
| `get_youtube` | Your channel: the last 7 counted days, history, videos and where viewers came from |
| `get_posting_rules` | The rules for approval, formats, length limits, your limits for agents, what is connected and whether a new version is out |
| `set_up_skill` | Records your answer without starting the dashboard or syncing posts. Keeps edited files in any encoding and stops on a read error. |
| `change_posting_settings` | After your yes, changes the daily limit for agents, or this profile's own accounts, weekly limit and permission to reply |
| `check_account_health` | Local account status including blocked Keychain access, pauses, limits, queued counts and next times for this profile |
| `list_posts` | Search with `query` or filter by account, platform, status and time. Returns matching versions only. |
| `check_duplicates` | Same or similar text on one account, excluding an optional current version |
| `reuse_post` | Make up to 12 independent drafts from a reviewed source version and revision |
| `list_snippets`, `save_snippet` | Read or add named text for accessible accounts |
| `suggest_schedule` | Suggest free local times for selected draft versions without making reservations |
| `get_performance_report` | Rank saved readings per account and compare 24-hour and 7-day coverage |
| `save_posts` | Write or update up to 200 posts. Use `media_version_id` to reuse an accessible local attachment. |
| `schedule_posts` | Pass individual `posts` or the unchanged suggestion as `reviewed_plan`. An agent draft without your approval waits for review. |
| `unschedule_posts` | Takes posts off the schedule and keeps their texts |
| `delete_post` | Deletes a version an agent wrote and you haven't approved |
| `read_inbox` | Checks one Threads, LinkedIn or Bluesky publication for recent replies |
| `get_post_insights` | Refreshes that publication's counters and returns saved readings |
| `respond_to_comment` | Sends one approved reply or LinkedIn like when the owner has enabled this profile |

## How to read the numbers

- A week of views or clones is seven **full days on GitHub's clock (UTC)**, ending yesterday. Today
  is shown separately, so a morning never looks like a drop.
- **No data** means nobody recorded it. It never means zero.
- Commits go back one year on the first run. Stars, forks, issues and releases go back to the start. Above 5,000 stars, only
  the first 5,000 have a day.
- A star that someone takes back stops counting.
- YouTube finishes counting a day two or three days later, on Pacific time, so its week ends earlier
  than GitHub's. It rounds large subscriber counts.

## Work on it

Read [Contributing](CONTRIBUTING.md) before making changes. It shows how to try a change without touching your own
Davandi. `npm run release` builds a fresh dashboard, compiles Davandi with the locked Rust dependencies and checks the
embedded dashboard files. `npm run verify` runs every check. See [Security](SECURITY.md) to report a vulnerability.

## How it's put together

One repo holds everything: programs in `apps/`, and the parts they share in `libs/`.

| Where | What |
| --- | --- |
| `apps/api` | The program: the dashboard's server, the connection for Claude and Codex, the key and the hourly update |
| `apps/ui` | The dashboard, built with SvelteKit into plain files that end up inside the program |
| `apps/site` | The [website](https://ashishkaloge.github.io/davandi/), built into plain files that GitHub Pages serves. It isn't part of the program. |
| `libs/history` | The history file, with all the SQL, and the numbers worked out from it |
| `libs/sources` | One module per place that numbers come from. GitHub and YouTube so far. |
| `libs/posting` | One module per platform that posts go to, the queue, and the limits for agents |
| `libs/ui` | Shared parts for any screen: buttons, inputs, switches, modals, icons, themes and fonts |

There is one layout, `apps/ui/src/routes/+layout.svelte`. It draws the sidebar and the heading, and a page only
fills the space inside it. A test goes through every page in every state and fails if anything around it
changes.

Pages use the parts in `libs/ui` and never style a button or pick an icon of their own. To add a
source, write a module in `libs/sources` that implements `Source`, give it its own tables in
`libs/history`, and start it from `apps/api/src/sync.rs`. To add a platform that posts, follow
[Adding a platform](docs/adding-a-platform.md).

The history is at `~/Library/Application Support/Davandi/davandi.db` on a Mac and
`~/.local/share/davandi/davandi.db` on Linux. To back it up, stop Davandi and copy the whole folder. The newest changes
can still be in a second file beside it, and your pictures and videos are in its `media` folder.

The look lives in two files in `libs/ui/src/styles`: `themes.css` holds what a theme or font may
change, and `tokens.css` says what each color, size and shape is for. The fonts are Anek Latin,
Inter, Instrument Sans and JetBrains Mono, all under the SIL Open Font License. Their licenses are
in `apps/ui/static/fonts`, and nothing loads from the internet.

## Licence

Copyright © 2026–2027 Ashish Kaloge

Davandi's code is under the [GNU Affero General Public License, version 3 only](LICENSE). Use it for anything, also at
work. Change it and share it as you like. If you share it, changed or not, or let other people use a changed version
over a network, give them its source code under the same licence. If that doesn't suit you, write to
ashishkaloge.dev@gmail.com about other terms.

The licence gives you no trademark rights in the name Davandi or its drum icon, as its section 7(e) allows. You may use
both for unchanged copies of Davandi, and say that your own version is based on it. If you publish a changed version for
other people to use, give it another name and icon, so that nobody mistakes it for Davandi. A fork that you only use to
prepare a pull request can keep them.

Fonts, platform icons and other people's work keep [their own licences](THIRD_PARTY.md). Davandi is independent. None of
the platforms it works with runs it or stands behind it.

Want to help? Start with [the contributing guide](CONTRIBUTING.md). Your work stays yours, and you accept the five short
[contributor terms](CONTRIBUTOR_TERMS.md) with one tick in your pull request.
