# Collaboration Hub redesign tasks

## Browser test results

The frontend production build passed. The redesigned app was tested on the local Docker stack.

- Verified account registration, invalid-password feedback, sign-in, sign-out, and session reload.
- Verified document creation, formatting, direct links, and live edit delivery to another tab. After reload, the document reopened but its draft text was blank. Draft persistence remains open.
- Verified whiteboard room creation and live drawing in a second tab. The mobile navigation opened at 390 px without page overflow.
- Verified LaTeX preview, the compile shortcut, keyboard pane resizing, the mobile preview and outline, and a PDF download from the server. DOCX remains unavailable.
- The full accessibility and 200% zoom sweep remains open.


## 1. Define the Ant Design theme

- [x] **Acceptance** — Add shared tokens to the existing component setup with a scoped editor theme. Existing screens retain their behavior.
- [ ] **Verification** — Run npm run build. Check the current sign-in and main tool screens before layout changes.
- **Dependencies** — Approve the LaTeX concept.
- **Likely files** — Shared styles and the existing Ant Design provider.

## 2. Redesign the LaTeX workspace

- [x] **Acceptance** — A compact toolbar and warm outline/source/preview layout preserve existing editing, templates, room and export actions. Narrow-screen tabs retain the draft and preview.
- [ ] **Verification** — Compile a sample, recover from invalid source, use the existing shortcut, switch views at 390 px, and open the exported PDF.
- **Dependencies** — Task 1.
- **Likely files** — LaTeXEditorPage, its stylesheet, and the Outline panel.

## Review checkpoint

- [ ] Approve the rendered LaTeX screen and verify compile and PDF export before applying the theme to the other screens.

## 3. Apply the approved theme to Workspace

- [x] **Acceptance** — Navigation opens all three tools. On narrow screens use a Drawer. Document entries show real data or a useful empty state.
- [ ] **Verification** — Open tools by keyboard, toggle navigation on mobile, and create a document.
- **Dependencies** — Review checkpoint after Task 2.
- **Likely files** — App, shared navigation, and workspace styles.

## 4. Restyle the account forms

- [x] **Acceptance** — Both modes keep labeled Email and Password, keyboard submission, loading, and errors.
- [x] **Verification** — Register, sign out, sign in, reload, and try invalid credentials.
- **Dependencies** — Review checkpoint after Task 2.
- **Likely files** — AccountGate and its stylesheet.

## 5. Apply the approved theme to Documents

- [x] **Acceptance** — Search, creation, formatting, direct links, and accurate connection state remain available. The picker becomes a Drawer on narrow screens.
- [ ] **Verification** — Create a document, reopen its link, edit and format text, and check keyboard access to Share.
- **Dependencies** — Task 3.
- **Likely files** — Document selector, editor page, and styles.

## 6. Apply the approved theme to Whiteboard

- [x] **Acceptance** — Room actions and drawing tools stay reachable. The toolbar leaves room for the canvas.
- [x] **Verification** — Join a room in two sessions, verify a drawing update, and repeat toolbar navigation at 390 px.
- **Dependencies** — Task 3.
- **Likely files** — Room selector, Whiteboard page, and existing toolbar.

## Integration checkpoint

- [ ] Confirm all tools work from the workspace, including direct links and narrow-screen controls.

## 7. Verify the complete local app

- [ ] **Acceptance** — The five screens share the theme. Local flows and accessibility checks pass.
- [ ] **Verification** — Run npm run build. Check 1440 px, 390 px, and 200% zoom, focus, reduced motion, errors, and long content.
- **Dependencies** — Tasks 2–6.
- **Likely files** — Existing components and styles if verification finds regressions.
