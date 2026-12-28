# Windows handoff and recovery

## Restricted testing

Use the standalone ZIP identified in [the welcome page](Windows-welcome.md). The owner selected a private ZIP via a named-recipient, read-only file share under the publisher’s control. No repository membership, anonymous download link, shared branch password or live campaign is needed. A GitHub draft is for maintainers only. Do not grant repository access to deliver a test.

1. Match the ZIP to the [channel record](Windows-builds.md). Verify the support responder can receive and answer a private test message before including their contact in a handoff. Check redistribution scope and notices. Use a separate copy of the ZIP with no player data. Leave public promotion and recruitment paused.
2. Set a seven-day access window per recipient. If the service cannot restrict and revoke a single recipient or enforce expiry, stop. Send the deadline including time zone and SHA-256 separately via the verified private channel.
3. Use two authorized test accounts without repository access. While the grant is active, check both signed-out and uninvited download attempts. Only the invited account may receive file bytes. Match the downloaded file's length and SHA-256 against the [pilot record](Windows-builds.md). Extract, open and play to the first response. Leave a draft and quit.
4. Revoke the invited recipient before the deadline. Check that fresh downloads fail. Open the copy already on disk and confirm the save and draft return and another turn works.
5. For expiry, use a separate seven-day grant and let it expire naturally. Verify a complete download shortly before the deadline. Recheck both routes after the UTC cutoff. If access comes from a parent folder or group, fix that first and repeat the denial checks. Repeat the player exercise on a clean profile with an unfamiliar tester when authorized.
6. Updates use a new verified ZIP and private handoff. Preserve the prior folder and copy of Player Data. Never update the bytes behind a tested link in place.

**Check the bytes.** For every denial, use a fresh session with the cache disabled. Test the invitation and the final file address reached after any redirects. Try a new download and a partial download or resume request. A locked preview alone can miss a still-working file address. Even a partial ZIP response fails the check. A cached response is inconclusive. Hold delivery if any excluded role gets ZIP bytes or any check is missing.

Record the commit, file length and hash, grant and cutoff times in UTC, download and resume results for each role and route, first reply and post-revocation resume result. Keep account names, addresses, links and transcripts out of public evidence. A missing result keeps external delivery on hold.

## A problem on launch day

The release coordinator checks reports at launch, 24 hours and 72 hours and immediately on credible severe reports. Pause promotion, access grants and rollout for missing files, a failed install, a lost or exposed save, an unsafe report route or a distribution concern. Contact the publisher via the handoff, and use Publishing Support for a Steam delivery problem. Collect the build, affected scope and minimal fictional reproduction. Never request account secrets or a campaign in a public thread.

With player consent, preserve the affected installation and save separately. Reproduce on a disposable copy. A safe fallback uses the older binaries **and their own matching pre-update backup**, in a different directory. A newer campaign can contain events an older reader cannot interpret. Never downgrade the only save or assume Steam rollback rolls back data. If losing new progress is unacceptable, retain the newer backup for forward recovery. Reopen Library, check the correct fork, draft and last exchange, then send once. Verify the next cold resume before suggesting that recovery to others.

### When all four sessions are open

**Edit turn** and **Continue from here** need a free session for the new timeline. In **Library**, select another open session. Open **Settings** there and choose **Close session and keep save**. Return to the timeline you want to branch from. If you edit a turn, review your revised draft in the new timeline before sending it.

### When a transfer succeeds but Library does not refresh

If LocalLore cannot confirm an import, keep the archive and restart the game. Check **Library** for the story before importing again. The save and its dialogue may already be on disk even if the confirmation never arrived.

If the confirmation says the adventure was imported or restored, keep the original archive and avoid transferring it twice. Choose **Open restored adventure** or **Open imported story** when available or restart LocalLore to refresh Library. If the message also mentions saved dialogue, restart before continuing. A restored adventure may require a restart to load its saved reader preferences.

### Verify an existing standalone installation

After quitting LocalLore, the release operator can compare an existing portable installation with its exact reviewed ZIP. From the repository, supply the matching ZIP, independently recorded full SHA-256 and source commit, and the installed folder (use the disposable copy for recovery rehearsals):

```powershell
python scripts/stage-steam.py $zip --verify-standalone --sha256 $sha --source-commit $commit --played-installation $installed
```

Success reports `played_installation_payload_verified: true`. The check hashes the shipped files, reports unexpected or missing payload files and skips the exact top-level `Player Data` directory without opening its contents. It rejects a linked installation or a linked `Player Data` directory. The check leaves files untouched, so save recovery still needs a separate backup and cold-resume rehearsal. If a shipped file differs, preserve your original copy and extract the verified ZIP into a fresh folder before restoring a matching backup. For a fresh extraction use `--verified-extraction $installed` instead. It requires the complete original file roster without player data. Steam staging does not accept `--played-installation`.

Before resuming distribution, repeat the affected checks on the bytes a recipient receives. Have the owner confirm the exact version and channel. Use a normal customer account to check the public Windows purchase or free acquisition path, installed build, both stories, a first local reply, cold return, title handoff and help after launch and again after the first update. Record the change and any remaining failures without personal data.
