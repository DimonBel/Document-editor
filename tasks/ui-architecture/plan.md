# Frontend architecture refactor

Keep the current UI and editor behavior while making the frontend easier to change. Start with LaTeX, where one 821-line React file owns rendering, editor state, iframe messages, exports, collaboration, and dialogs. Each extraction should leave a working screen.

## What to split

| Current file | Lines | Proposed boundary |
| --- | ---: | --- |
| [LaTeXEditorPage.tsx](../../frontend/src/pages/LaTeXEditorPage.tsx) | 821 | Page composition, workspace panels, compile and preview, browser and server export, room controls, templates |
| [LaTeXEditorPage.css](../../frontend/src/pages/LaTeXEditorPage.css) | 507 | Keep page layout and breakpoints together. Move editor-specific rules into grouped LaTeX stylesheets under `src/styles/`. |
| [DocEditorPage.tsx](../../frontend/src/pages/DocEditorPage.tsx) | 322 | Separate the editing surface and formatting toolbar from the socket lifecycle and library controls. |
| [App.tsx](../../frontend/src/App.tsx) | 229 | Move URL parsing, deep-link loading, history handling, and workspace navigation into app-level navigation. |
| [useCollaboration.ts](../../frontend/src/features/collaboration/useCollaboration.ts) | 224 | Keep the existing Konva canvas and drawing tools. Separate batching or throttling from the room session only where they can be verified independently. |

## Module boundaries

```mermaid
flowchart TD
  App["App shell and navigation"] --> Pages["Lazy-loaded page composition"]
  Pages --> Latex["LaTeX workspace"]
  Pages --> Docs["Document workspace"]
  Pages --> Board["Whiteboard workspace"]
  Latex --> Preview["Preview and compile lifecycle"]
  Latex --> Export["LaTeX export module"]
  Latex --> Rooms["LaTeX room controls"]
  Docs --> DocSession["Document editing session"]
  Board --> BoardSession["Whiteboard room session"]
  Export --> Core["Existing API and WebSocket clients"]
  Rooms --> Core
  DocSession --> Core
  BoardSession --> Core
  Pages --> Shared["Theme and shared UI"]
```

Keep the lazy page entry points in `pages/`. They wire feature components and pass typed inputs and actions. Feature code belongs beside its existing owner, such as `features/latex`, `features/doc`, `features/canvas`, or `features/collaboration`. Use `shared/` for pieces with real callers across features. Features can import shared UI and existing `core/` adapters. Those lower layers should stay independent of pages.

Within LaTeX, move templates and CodeMirror configuration beside Source, group outline and symbol components with the source editor, and let the preview module own iframe readiness and compile status. The room module owns the room form, fetch, join, leave, and commit flow. The workspace owns pane size, mobile selection, and outline visibility. Keep long-lived editor and iframe instances mounted when switching mobile tabs. Leave the existing Zustand stores in place during extraction, with a single owner for each state value.

Aim for a LaTeX page entry around 150 lines once it mostly composes modules. Use responsibility and readability to decide boundaries. Avoid wrappers that only pass through props, globalizing local state, or creating a second copy of existing state. Keep current Ant Design, CodeMirror, Konva, dependencies, routes, and public APIs.

## Proposed file tree

Application code lives under `app/`, `pages/`, and `features/`. UI CSS lives in a separate `src/styles/` tree grouped by area. A group uses as many stylesheets as it needs.

```text
frontend/src/
├── App.tsx
├── app/
│   ├── AppShell.tsx
│   ├── theme.ts
│   └── useWorkspaceNavigation.ts
├── pages/
│   ├── LaTeXEditorPage.tsx
│   ├── DocEditorPage.tsx
│   └── WhiteboardPage.tsx
├── features/
│   ├── latex/
│   │   ├── latexExport.ts              # Browser PDF, server PDF, and DOCX operations
│   │   ├── workspace/                  # Toolbar, pane layout, view switching
│   │   │   ├── LatexWorkspace.tsx
│   │   │   ├── LatexToolbar.tsx
│   │   │   ├── useLatexExport.ts
│   │   │   └── usePaneLayout.ts
│   │   ├── editor/                     # Source editing, symbols, outline
│   │   │   ├── LatexSourcePanel.tsx
│   │   │   ├── OutlinePanel.tsx
│   │   │   ├── useOutline.ts
│   │   │   ├── SymbolPalette.tsx
│   │   │   ├── symbols.ts
│   │   │   ├── templates.ts
│   │   │   └── editorExtensions.ts
│   │   ├── preview/                    # Iframe and compile lifecycle
│   │   │   ├── LatexPreviewPanel.tsx
│   │   │   └── useLatexPreview.ts
│   │   ├── collaboration/              # LaTeX room and commit workflow
│   │   │   ├── LatexRoomDialogs.tsx
│   │   │   └── useLatexRoom.ts
│   │   └── utils/                      # Pure LaTeX document helpers
│   │       └── extractOutline.ts
│   ├── doc/                           # DocLibrary, editing, document session
│   ├── room/                          # Existing room list and create form
│   ├── canvas/                        # Existing Konva rendering and tools
│   └── toolbar/
├── shared/
│   └── components/
│       ├── ErrorBoundary.tsx
│       ├── StatusBadge.tsx
│       └── EditorIconButton.tsx         # Candidate once two editors share it
└── styles/
    ├── tokens.css
    ├── globals.css
    ├── app-shell.css
    ├── shared/
    │   └── editor-controls.css
    ├── latex/
    │   ├── workspace.css               # Header, grid, breakpoints, pane visibility
    │   ├── editor.css                  # CodeMirror, outline, and symbols
    │   └── preview.css                 # Preview states and paper surface
    ├── documents.css
    ├── whiteboard.css
    ├── workspace.css
    └── account.css
```

### LaTeX export module

`features/latex/latexExport.ts` is the TypeScript entry point for browser PDF, server PDF, and DOCX exports. It owns file generation and downloads. Keep the browser PDF renderer and Blob download helper private to the module. Continue lazy-loading the browser PDF libraries, using the existing server PDF API, and preserving the current DOCX response handling.

`workspace/useLatexExport.ts` captures the source when the user starts an export and manages progress, errors, and notifications. For browser PDF, it asks the preview module to return HTML for that source snapshot and passes the result to `latexExport.ts`. The preview module retains its iframe messaging, and the export module cleans up temporary rendering resources. If a format grows enough to need its own file, move out its implementation and keep the same `latexExport.ts` entry point.

### TypeScript utilities and hooks

Use `features/latex/utils/` for pure LaTeX document operations with clear inputs and outputs. Start by moving the existing `extractOutline` parser and its result type out of `outline.ts`. Keep the React memoization in `editor/useOutline.ts`. Preserve the parser’s heading levels and source line numbers so outline navigation behaves the same.

Keep helpers specific to one workflow beside their callers. For example, pointer and keyboard resizing can share a private ratio-clamping function in `workspace/usePaneLayout.ts`. Keep `useLatexRoom.ts` under `collaboration/` because it owns room state and async actions. Templates and symbols stay with the source editor.

Introduce `shared/utils/` when a feature-independent function has callers in two or more features. Give each utility a name that describes what it does. Before extracting one, check for an existing equivalent and route callers through it where the behavior matches. Remove superseded copies and unused exports.

### Stylesheet loading

Load tokens and global rules once at startup. Import each feature stylesheet from its lazy page or feature entry. Keep selectors scoped to the relevant screen, and keep viewport breakpoints in the layout stylesheet that owns them. For sizing driven by input, such as dragging the LaTeX divider, set a CSS custom property from TSX and keep the layout rules in CSS. The existing standalone preview iframe assets keep their own loading boundary.

## Reuse and cleanup

| Candidate | Plan |
| --- | --- |
| Connection status | Reuse the existing `StatusBadge` already used by Documents and Whiteboard. Use it in LaTeX where the same connection states apply. Keep compile status in the preview workflow. |
| Room picker and create form | Adapt the existing `RoomList` and `CreateRoomForm` where their inputs match both editors. Keep Whiteboard navigation and LaTeX commit behavior in their own features. |
| Editor icon buttons | Compare the document formatting and Whiteboard tool buttons. Extract the repeated Ant Design button, tooltip, accessible name, and pressed-state pattern once both callers can use it. Keep tool behavior in each editor. |
| Document picker | Continue reusing `DocLibrary` for the Workspace, Documents screen, and editor drawer. |

Use actual callers to justify shared components. As each replacement lands, remove the superseded implementation, unused imports and exports, and styles with no remaining callers. Check lazy imports, generated class names, responsive states, and iframe styles before deleting rules. Use existing Ant Design primitives directly for one-off controls.

## Implementation order

1. Record a browser baseline. Extract LaTeX templates and source configuration, then isolate preview and export.
2. Move LaTeX room controls and workspace panels. Move their CSS into the dedicated styles tree and verify responsive behavior.
3. Apply the same separation to Documents and app navigation. Review Whiteboard after these extractions and split its collaboration hook only where the boundary improves readability.
4. Consolidate verified shared patterns and remove their obsolete copies. Run the complete build and browser check.

The [task checklist](todo.md) contains dependencies, acceptance criteria, and checkpoints.

## Regression risks

| Risk | Verification |
| --- | --- |
| Source, cursor, or last preview disappears on tab switches | Compile and switch between panes on desktop and at 390 px. Check that typed source and preview remain available. |
| Preview listener or export cleanup breaks | Keep the existing iframe origin and sandbox rules. Exercise ready, success, error, browser PDF, and server PDF. Check that listeners and temporary iframes are cleaned up on exit and failure. |
| Room changes create duplicate listeners or drop queued updates | Open the same room or document in two tabs, edit, disconnect, reconnect, switch rooms, and confirm that updates are delivered once. |
| URLs and lazy entry points change | Open direct document and room links, use Back and Forward, and build through the production entry point. |
| A pre-existing issue is mistaken for a refactor regression | Record the known blank document draft after reload and unavailable DOCX export separately. Fixes for these behaviors call for their own scope. |

Approval is needed before implementation. The [visual redesign checklist](../todo.md) remains available for its outstanding checks.
