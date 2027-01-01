# Signed claims

Status: built, not deployed.

A claim is a frozen copy of what the record showed for a person's projects and dates: the counted stretches, the
counting rules that stored them, the totals per day, the late-upload figures, and `chains_hash`, the hash of the chain
records (each computer's chain head, event count and latest [receipt](receipts.md)). The server hashes the canonical
JSON (BLAKE3) and signs it with `PARALLAX_SERVER_KEY`. The text is stored as it was signed and never rewritten: later
counting and cuts do not touch it. A server without a key still keeps the claim, unsigned.

Only a verified program asks for one ([program-api.md](program-api.md#claims)), naming the projects. Only that program
fetches it, and only while it stays verified, the person stays connected, their record is open to it and none of those projects is hidden. The person
gets it in the account export. Deleting the account deletes its claims.

Claims made for submissions to the old review desk stay: their owner fetches them at
`/api/app/claims/{submission}` and in the export. No program can fetch them.

## Fetching one

The file is `{round, claim, hash, key_id, signature}`, where `claim` is the signed text.

The person's copy also has `chains`: the records as JSON text, whose BLAKE3 hash is the claim's `chains_hash`. A
program does not get them, because the counts, heads and receipt times show work outside the projects of the claim, also
hidden ones.
`parallax verify-claim` checks `chains` against the hash when the file has it.

**To be agreed with Joel:** the program endpoint and the shape of the claim are a proposal. It follows the rules of the
other program reads (the key's own program, the `review` scope still allowed, each read in the person's activity log). It
gives a program's server one thing it did not get before: the stretches, with start and end, of what it asked for.

## Checking one

    curl -s https://SERVER/api/v1/keys > keys.json
    parallax verify-claim claim.json --keys keys.json

or `--key ID:KEY`. The check is offline. Take the keys from the server, never from whoever hands you the claim.

A good signature shows that this server made this statement and that nobody changed it since. It does not show that the
work was done: see what [receipts](receipts.md#what-can-still-be-faked) can and cannot show. Whoever holds the server's
key can sign anything.
