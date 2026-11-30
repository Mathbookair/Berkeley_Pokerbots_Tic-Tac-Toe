# Publish the participant site on GitHub Pages

The site lives in `web/`. It uses static HTML, CSS, and browser JavaScript. The build script copies the site and archives the current Python and C++ starter source into public downloads.

## Enable Pages

1. Open **Settings → Pages** in the Berkeley Pokerbots repository. Under **Build and deployment**, set **Source** to **GitHub Actions**.
2. Merge the site changes to `main`. The **Participant website** workflow will build and deploy the site from that branch. To deploy again after enabling Pages, go to **Actions → Participant website → Run workflow**, choose `main`, and start the run.
3. Open the URL shown by the deploy job or in **Settings → Pages**. The expected project URL is [mathbookair.github.io/Berkeley_Pokerbots_Tic-Tac-Toe/](https://mathbookair.github.io/Berkeley_Pokerbots_Tic-Tac-Toe/).
4. Open the board controls, download each starter, and try the browser ZIP check with the Python download. If the deploy job reports that Pages is unavailable, recheck the Pages source and the repository’s Pages permissions before rerunning.

## Preview changes locally

From the repository root, run the build and serve its output.

```bash
python3 scripts/build-pages.py
python3 -m http.server 8000 --directory target/pages
```

Open [http://localhost:8000](http://localhost:8000). Use `python` instead of `python3` if that is the command for Python 3 on your system. After making changes, run the build again and refresh the browser. Run the frontend tests with Node.js 22 or later.

```bash
node --test web/tests/*.test.mjs
```

## Open official submissions later

The Pages site is public. It hosts the guide, starter downloads, and a browser-local ZIP check. Keep participant ZIPs, credentials, and private data out of GitHub Pages and this repository.

Once the private submission service is deployed, set `submissionPortal` in `web/site-config.mjs` to its public HTTPS entry URL and merge the change. The site will show an **Open submission portal** button. That service handles sign-in, private ZIP storage, and worker validation. The staff validator and its deployment instructions are in the [worker runbook](submission-worker.md).
