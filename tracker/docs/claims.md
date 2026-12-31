# Signed claims

Status: built, not deployed.

When a program sends a submission in, the server freezes what stands behind it in the same transaction, once for each
round: the counted stretches, the counting rules that stored them, the totals per day, the late-upload figures, and
`chains_hash`, the hash of the chain records (each computer's chain head, event count and latest
[receipt](receipts.md)). It hashes the canonical JSON (BLAKE3) and signs it
with `PARALLAX_SERVER_KEY`. The text is stored as it was signed and never rewritten: later counting, cuts, appeals and
reopening do not touch it. The desk shows how much of it is still counted today.

A server without a key still keeps the claim, unsigned. Submissions sent before this have none. Deleting the account
deletes its claims with its submissions.

A program can also ask for a claim about a person's projects and dates with no submission behind it
([program-api.md](program-api.md#claims)). It has the same type, `external_ref` in place of `submission`, `projects`,
`final`, and `claimed_secs` null when the program stated no hours. Only that program fetches it, and only while the
person still allows those projects and dates. The person gets it in the account export.

## Fetching one

The file is `{round, claim, hash, key_id, signature}`, where `claim` is the signed text. `?round=N` asks for an earlier
round.

The participant and the reviewers also get `chains`: the records as JSON text, whose BLAKE3 hash is the claim's
`chains_hash`. A program's server does not, because the counts, heads and receipt times show work outside the projects
that were sent in. `parallax verify-claim` checks `chains` against the hash when the file has it.

| Who | Address |
| --- | --- |
| The participant | `GET /api/app/claims/{submission}` |
| A reviewer of the program, while it is connected | `GET /api/programs/{p}/submissions/{id}/claim-file` |
| The program's server, with its key, while it is connected | `GET /api/v1/program/submissions/{id}/claim` |

**To be agreed with Joel:** the program endpoint and the shape of the claim are a proposal. It follows the rules of the
other program reads (the key's own program, the `review` scope still allowed, each read in the person's activity log). It
gives a program's server one thing it did not get before: the stretches, with start and end, of what it sent in.

## Checking one

    curl -s https://SERVER/api/v1/keys > keys.json
    parallax verify-claim claim.json --keys keys.json

or `--key ID:KEY`. The check is offline. Take the keys from the server, never from whoever hands you the claim.

A good signature shows that this server made this statement and that nobody changed it since. It does not show that the
work was done: see what [receipts](receipts.md#what-can-still-be-faked) can and cannot show. Whoever holds the server's
key can sign anything.
