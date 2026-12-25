# Frontend architecture tasks

## Implementation and verification notes

- The LaTeX source, preview, export, room and layout responsibilities were extracted. Documents now have a separate session hook and editor component. Navigation is in an app hook, and CSS is grouped under `src/styles/`.
- The frontend production build and Docker frontend image build passed. Vite reports an existing large-chunk warning.
- On the configured local origin, account sign-in, document creation and two-tab document updates, Whiteboard room creation and two-tab drawing, LaTeX preview and both PDF export actions, LaTeX room creation, and Back/Forward between Workspace and LaTeX were exercised. DOCX displays the existing unavailable message, and LaTeX compilation recovers afterward.
- Further browser checks passed for document search, bold formatting and the copied share URL, LaTeX Math template and starred outline heading, symbol insertion, keyboard pane resizing and compile shortcut, two-tab LaTeX source updates, commit confirmation, and room leave. At 390 × 844, mobile navigation, the outline drawer, and switching between compiled preview and source worked.
- Browser and server PDF downloads produced PDF files. Browser PDF was downloaded twice. A changed title appeared in the downloaded browser PDF, but inspecting its rendered page showed duplicated and distorted math. The server PDF rendered the same sample formula correctly. DOCX reports that it is unavailable in this build and compile recovers afterwards.
- Document text was empty after reloading a direct link. The document WebSocket currently relays operations without restoring a saved snapshot. LaTeX commits are stored only in the browser's in-memory state, so the commit confirmation does not establish durable storage.
- After restarting doc-service, an already-open document tab showed Connected but its next edit was not received by a newly opened tab. Reloading the first tab restored live updates. The browser PDF contained the modified source title after auto-compile; exporting during an in-flight preview update remains unverified.
- Whiteboard batching remains in its collaboration hook because it shares the socket and timer lifecycle.

## 1. Record the frontend baseline

- [ ] **Acceptance** — Build passes and the browser baseline records enabled flows, existing issues, and the major entry points.
- [ ] **Verification** — Run npm run build from frontend/. Check LaTeX source, preview and export, document and room links, and two-tab editing or drawing.
- **Dependencies** — Plan approval
- **Likely files** — Existing pages and the baseline in this task list.
- **Estimated scope** — Small.

## 2. Extract LaTeX source setup

- [ ] **Acceptance** — Templates and CodeMirror configuration live in the source editor. The outline hook uses the pure parser from LaTeX utils. Applying a template and inserting symbols preserve the existing source behavior.
- [ ] **Verification** — Build and test default source, template selection, symbol insertion, and outline jumps. Check that regular and starred headings still return the expected levels and source line numbers.
- **Dependencies** — Task 1
- **Likely files** — LaTeXEditorPage.tsx, LaTeX template/source modules, editor/useOutline.ts, and utils/extractOutline.ts.
- **Estimated scope** — Medium.

## 3. Isolate LaTeX preview messages

- [ ] **Acceptance** — One module owns iframe readiness, compilation, and preview errors. UI receives explicit state. Listeners are removed on unmount and existing sandbox and origin restrictions hold.
- [ ] **Verification** — Build and verify preview readiness, shortcut, auto-compile, error and recovery, then leave and reopen the editor.
- **Dependencies** — Task 2
- **Likely files** — LaTeXEditorPage.tsx and preview hook/panel.
- **Estimated scope** — Medium.

### Checkpoint after task 3

- [ ] The original compile and preview flow works after moving source setup and the iframe lifecycle.

## 4. Extract the LaTeX export module

- [ ] **Acceptance** — `latexExport.ts` exposes the browser PDF, server PDF, and DOCX operations and owns download cleanup. The workspace hook owns export state and requests the matching HTML snapshot from preview for browser PDF. Server export still calls the existing API.
- [ ] **Verification** — Build and download both PDF variants. Start browser export after changing the source and check that the PDF matches the captured source. Check failure recovery, repeated export, cleanup of temporary iframes, and the current DOCX outcome.
- **Dependencies** — Task 3
- **Likely files** — `LaTeXEditorPage.tsx`, `latexExport.ts`, `workspace/useLatexExport.ts`, and `preview/useLatexPreview.ts`.
- **Estimated scope** — Medium.

## 5. Move LaTeX room controls

- [ ] **Acceptance** — A feature module owns room selection, lifecycle actions, and commit dialogs. The page shares the same source and collaboration session throughout.
- [ ] **Verification** — Build and test create, join, leave, and commit. Verify a source update with two tabs.
- **Dependencies** — Task 4
- **Likely files** — LaTeXEditorPage.tsx, room module, and existing LaTeX collaboration hook.
- **Estimated scope** — Medium.

## 6. Compose LaTeX panels and organize the CSS tree

- [ ] **Acceptance** — The page primarily composes the toolbar, outline, source, preview, and room controls. The workspace uses the LaTeX export module through its hook. CSS loads from src/styles/latex, where workspace.css owns the layout and breakpoints.
- [ ] **Verification** — Build and test desktop and 390 px layouts, keyboard resizing, drawer focus, and pane switching without clearing the editor or preview.
- **Dependencies** — Task 5
- **Likely files** — LaTeX page, workspace and panel subfolders, and grouped styles under src/styles/latex.
- **Estimated scope** — Medium.

### Checkpoint after task 6

- [ ] LaTeX works as one complete screen after the refactor. Review the module boundaries and run both export paths before expanding.

## 7. Separate document editing from transport

- [ ] **Acceptance** — The document component owns editing and formatting. The session hook owns reconnect, message handling, debounced sends, and cleanup. The toolbar and writing surface use scoped rules in src/styles/documents.css. The current HTML sanitization remains in place.
- [ ] **Verification** — Build and test search, create, format, Share, direct links, and live updates in two tabs. Compare reload behavior with baseline.
- **Dependencies** — Task 6
- **Likely files** — DocEditorPage.tsx, document toolbar and writing surface components, documents.css, and the document session hook.
- **Estimated scope** — Medium.

## 8. Extract app navigation

- [ ] **Acceptance** — Route matching and navigation lifecycle live in app code. Existing lazy page imports, Back/Forward, URL patterns, and shell actions remain available.
- [ ] **Verification** — Build, test Workspace navigation, open direct room and document URLs, and test Back and Forward without duplicate history entries.
- **Dependencies** — Task 6. Coordinate with Task 7 on document selection.
- **Likely files** — App.tsx and app navigation module.
- **Estimated scope** — Small.

## 9. Review the Whiteboard collaboration boundary

- [ ] **Acceptance** — Canvas rendering and tools retain their current owners. Extract batching or throttling only if it has a clear, independent boundary.
- [ ] **Verification** — Build and verify join, draw, remote update, and reconnect in two tabs. If there is no extraction, record the reason.
- **Dependencies** — Task 6. Can run alongside Tasks 7 and 8.
- **Likely files** — Existing canvas, collaboration hook, and a focused helper if justified.
- **Estimated scope** — Small.

### Checkpoint after task 9

- [ ] Documents, navigation, and Whiteboard behave as recorded in the baseline.

## 10. Consolidate shared UI and remove obsolete code

- [ ] **Acceptance** — Shared UI has at least two actual callers. Any helper moved to shared/utils has callers in two or more features and imports no feature code. Superseded components and helpers, unused imports and exports, and orphaned CSS rules are removed after checking dynamic and lazy callers.
- [ ] **Verification** — Run the frontend build and revisit shared room, status, and toolbar controls with keyboard and pointer. Check narrow-screen styles and iframe rendering after CSS moves.
- **Dependencies** — Tasks 6–9. Reuse candidates can be introduced during those slices.
- **Likely files** — Existing shared components, room controls, editor toolbars, and grouped styles.
- **Estimated scope** — Split by shared component where needed.

## 11. Verify integration and module boundaries

- [ ] **Acceptance** — Build and browser flows pass against the baseline. Page entries compose features, imports follow the intended direction, and each new module has a clear owner.
- [ ] **Verification** — Run npm run build in frontend/. Compare sign-in, editors, export, direct links, collaboration, and keyboard use at desktop and mobile widths.
- **Dependencies** — Task 10
- **Likely files** — Changed frontend modules and the verification results in this checklist.
- **Estimated scope** — Small.
