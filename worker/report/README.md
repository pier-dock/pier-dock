# Pier report worker

Receives reports from the app and opens them as issues in `REPO`, so reporting doesn't require a GitHub account. Runs on the Cloudflare Workers free plan.

## Deploy

1. Create a fine-grained personal access token for the repository with only **Issues: Read and write**.
2. From this directory:

   ```sh
   npx wrangler deploy
   npx wrangler secret put GITHUB_TOKEN
   ```

3. Put the deployed URL in `REPORT_ENDPOINT` in `src-tauri/src/report.rs`.

The endpoint is compiled into every released version of Pier, so keep this Worker's name and the Cloudflare account's `pier-dock.workers.dev` subdomain: changing either breaks reports from installed copies.

## Moving the repository

A fine-grained token only reaches repositories of the account or organization that owned them when it was created, so `GITHUB_TOKEN` stops working when Pier moves to another organization. `NEXT_REPO` and `NEXT_GITHUB_TOKEN` cover the move:

1. Before the move, deploy this version. Without `NEXT_GITHUB_TOKEN` it behaves as before.
2. Transfer the repository. If its new name isn't the one in `NEXT_REPO`, fix it and deploy again.
3. Create a fine-grained token with the new organization as resource owner, only that repository, and only **Issues: Read and write**. Then run `npx wrangler secret put NEXT_GITHUB_TOKEN`, which takes effect without another deploy.
4. Send a test report from Pier without a GitHub account connected.
5. Later, set `REPO` and `GITHUB_TOKEN` to the new values, remove the `NEXT_*` ones, and revoke the old token.

Between steps 2 and 3 reports aren't lost: Pier gets an error and opens the pre-filled issue page in the browser instead.

## Request

`POST` JSON `{ "kind": "bug" | "enhancement", "title": string, "body": string }`. Replies `{ "url": string }` with the issue URL. Limited to 5 reports per minute per IP.
