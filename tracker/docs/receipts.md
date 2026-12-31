# Upload receipts

Status: built, not deployed. A hash chain shows that a log was not edited after it was uploaded. It does not show when
it was written: a whole history can be invented offline and uploaded in one go. Receipts narrow that down.

## How it works

1. Each accepted upload is answered with a receipt, signed by the server: key id, device, chain head, event count, the
   server's time and 32 random bytes.
2. The tracker leaves it in `receipt.json`. The recorder, the only writer of the log, seals it as a `receipt` event just
   before the next real event. So a receipt on its own never makes something to upload.
3. Everything chained after a sealed receipt was written after the server's time in it, because nobody could have known
   its random part earlier. Everything in an upload was written before the server got it.
4. The server accepts a sealed receipt only when it signed it and issued it for that device. For each run of a chain it
   stores both bounds (`chain_stretches`). A receipt it does not accept is ignored; the upload is still taken.

## What a reviewer sees

Seconds only, as `written` on a submission:

- `counted_secs`: the counted time looked at.
- `uploaded_late_secs`: first uploaded more than 48 hours after it happened.
- `late_without_receipt_secs`: of that, on a computer that has sealed receipts, with none from within 48 hours of it
  chained before it. A computer that never sealed one (an older tracker, a server without a key) is only "uploaded
  late". Time from before a computer's first receipt cannot have one, so it can show here on a computer that seals now.
- `receipts_in_use`: whether any computer behind the time ever sealed a receipt.

The `late_upload` check also says where no receipt from around then precedes the time. Only events the recorder writes as
it sees them are looked at (`present`, `focus`, `file_save`, `editor_document`); agent logs and git are read later by
design. None of this changes counted time or trust. Offline people are common: the words are "uploaded late".

## Compatibility

A tracker that does not know receipts ignores the field. A server that gives none leaves the tracker as before. An older
server takes a log with `receipt` events in it, and an older tracker reads them as a kind it does not know.

## Keys

`PARALLAX_SERVER_KEY=id:seed` signs (the seed is 32 random bytes in base64: `openssl rand -base64 32`). Unset, no
receipts are issued and the server starts as usual. A malformed value stops the start. To rotate, move the old public
key to `PARALLAX_SERVER_OLD_KEYS=id:publickey,...` and set a new `id:seed`; receipts signed by the old one still count.
`GET /api/v1/keys` lists the public keys, the current one first.

## What can still be faked

- An invented log written in real time, with a tracker that uploads it as it goes, has on-time uploads and real
  receipts. Receipts say when it was written, not that a person did the work.
- A forger who got one receipt and went quiet can later invent the time since, up to 48 hours back, and it reads like a
  computer that was on time or nearly so. Older than that it reads as uploaded late.
- Time within 48 hours of an upload is never called late.
- A forger who leaves receipts out altogether is only shown as uploaded late.
- A receipt pins the lower bound only for what follows it in the chain, not for what was recorded before it.
