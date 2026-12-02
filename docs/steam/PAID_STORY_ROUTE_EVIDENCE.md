# Paid story route: public Steamworks evidence

## Follow-up for App 5780070, December 2, 2026

Valve describes a **Ready-To-Use Workshop** in which Steam can sell eligible contributions, collect author tax and banking information, and pay authors and the game developer. Its **Curated Workshop** instead places pricing with the developer. The November 30 inference below about who must pay creators applies only to the sources reviewed that day. [Ready-To-Use Workshop](https://partner.steamgames.com/doc/features/workshop/readytouse) · [Workshop types](https://partner.steamgames.com/doc/features/workshop)

A published example of Valve’s revenue-sharing terms lets a publisher offer a contributor suggested price categories while retaining ultimate discretion. It measures a contributor’s share against adjusted gross revenue. LocalLore proposes 90% of the amount *remaining after Steam’s share*. Ask Valve to identify the enabled route, the supported creator price choices, the relevant percentage base and how a refund appears on each party’s statement. Another game's terms establish what questions to ask. The owner still needs the terms that apply to this app. [Published Workshop terms for another app](https://steamcommunity.com/workshop/workshoplegalagreement/?appid=730&l=english)

If Valve recommends Inventory, the partner can test a configured Item Store privately using its documented sandbox and a priced item definition. That exercise checks an entitlement without charging a Wallet. Separately reconcile a redacted monthly statement and any author payment to the agreed terms. Steam describes gross sales, adjustments and contractual revenue share separately in monthly reporting. For a DLC route, the partner first needs a dedicated DLC App ID and package entitlement for the test account. [Item Store testing](https://partner.steamgames.com/doc/features/inventory/itemstore) · [Reporting and payments FAQ](https://partner.steamgames.com/doc/finance/payments_salesreporting/faq) · [DLC testing](https://partner.steamgames.com/doc/store/application/dlc)

## Initial research, November 30, 2026

**Status: research note for M13.07 (#558), 2026-11-30. Nothing here is verified against the partner dashboard, and no paid route is chosen or enabled.** It records what *public* Steamworks pages say and, equally important, what they do not. Do not advertise paid creator publishing from this note. Pages were fetched by an automated reader; for several long pages only the first part was read verbatim and the rest was summarized, so each claim carries its page and a confidence flag. Re-check against the live pages and the partner account before relying on any of it.

## What the public pages say

| Topic | Statement | Page | Confidence |
|---|---|---|---|
| Workshop sales | For the *Curated* Workshop type, sold items need Steam Inventory to track who may equip them and an in-game store; "pricing is controlled by the developer". | features/workshop | read verbatim |
| Inventory pricing | The developer defines item prices in Inventory item definitions; items are sold via the web Item Store, a custom in-game store, or a simple buy page. The page does not describe creators setting their own prices. | features/inventory | read verbatim |
| In-game purchases | In-game purchases go through the microtransaction API and are paid from the Steam Wallet. | features/microtransactions | partly summarized |
| DLC | Free or paid DLC is sold through the store; each DLC has its own app ID and store page; price changes go through standard Steam review. | store/application/dlc, store/freetoplay | partly summarized |
| Payouts | Money goes to the Steamworks *partner account*, monthly by EFT, about 30 days after the sale, subject to a minimum threshold (page states $100). Reports exclude refunds, chargebacks and taxes. | finance/payments_salesreporting | read verbatim |

## What the public pages do not say

- No page read states a platform revenue share for Workshop, Inventory or microtransactions.
- No page says Valve pays third-party creators directly. The evidence points to payment arriving at the developer's partner account, so any creator split would be administered by LocalLore. That is an inference, not a documented fact.
- No page read says third-party creators can set their own price, sell items, or receive royalties through Steam.
- Creator tax, identity and payout onboarding, and creator-specific minimums, are not covered.
- DLC pages read give no rule for splitting proceeds with a third party.
- The Workshop legal agreement, the app fee page, the Item Store page and the payments FAQ were linked but not read.

## Consequence for the #558 plan

The product promise (creator-chosen price, 90/10 split of net receipts) is **not shown to be supported by any public route**. On present evidence:

1. Official premium stories can ship as ordinary DLC (#559); the developer sets the price.
2. Creator-priced stories would need either a route confirmed in the partner account or an arrangement where LocalLore receives the money and pays creators itself. The latter has contract, tax and refund implications that need owner and qualified review.
3. Per #558, if no route meets the promise the blocker and alternatives are recorded; the promise is not quietly changed.

## Next verification steps (owner or partner-account access required)

- Ask Valve Steamworks support whether paid creator items with third-party payout are available to this app, and under what terms.
- Read the remaining linked pages and the Workshop legal agreement.
- Check the partner dashboard for Workshop, Inventory and DLC options and any enablement process.
- Only then draft creator terms, net-receipt definitions and worked examples.
