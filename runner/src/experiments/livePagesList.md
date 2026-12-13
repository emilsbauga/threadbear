---
id: livePagesList
name: Live pages list
title: Live pages: one list of every HTML page an agent showed or you opened, by project, with search
added: 2026-12-11
on: false
reminder: 1456249a
---

## What it does

Every HTML page an agent shows you in a reply or pins, and every one you open in the side pane, goes on one list: Live pages, in the bar down the left. It groups them by project, newest first, with each page's web link, whether it's shared and whether it holds data, and the page you pick opens beside the list. A project's threads get a Live pages panel with just that project's pages, and Open Anything (⌘K) finds a page by name. A switch hides the pages you only opened once. The list of files, the threads they came from and how often you opened them stay on this Mac in live-pages.json; only the web copies you already had are read from your backend.

## Lives in

`runner/src/live-pages-store.ts` (the record, the list and its requests), `pagesInEvent` in `runner/src/share-images.ts`, the store's wiring and `artifacts.manage`'s `source` in `runner/src/main.ts`, `artifactsList` in `runner/src/sync.ts`, `convex/sync.ts` and `convex/artifacts.ts`, and the Live pages page, panel and Open Anything group in `desktop/`. The contract is docs/protocol/connection.md, `artifacts.list`.

## Taking it out

Remove the store, its wiring in `main.ts` (keep `artifacts.manage` by path), `pagesInEvent`, the desktop page, panel and Open Anything group, and this file. Keep `sync:artifactsList` until no runner calls it, then drop it in a later backend version. live-pages.json in the data dir can be deleted.
