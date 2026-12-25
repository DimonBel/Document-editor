# Collaboration Hub UI redesign

Start with LaTeX. Use the app's existing Ant Design components with a warm, compact theme and keep the editor as the focus of the screen. Once the LaTeX screen is approved, carry its spacing, controls, and colors across the other tools.

## LaTeX editor direction

![Refined warm LaTeX workspace with a compact toolbar, outline, source, and paper preview](ui-redesign/latex-editor-refined.png)

The [earlier warm LaTeX concept](ui-redesign/latex-editor-concept.png) is the visual baseline. Keep the ivory background, spruce Compile button, narrow outline, and generous Source and Preview panes. The revision uses a shorter toolbar and smaller labels. The actual typeset document controls its own typography.

Use the existing Ant Design Button, Dropdown, Tooltip, and Tabs, with theme tokens scoped to the editor through ConfigProvider. Use CSS grid for the desktop panes. On narrow screens, use Source and Preview tabs and move Outline into a drawer. Keep CodeMirror, the last preview, keyboard shortcuts, templates, room actions, and PDF export working. [Ant Design ConfigProvider](https://ant.design/components/config-provider/)

## Other screen layout references

The earlier Sign In, Workspace, Documents, and Whiteboard mockups still show useful layouts. Apply the same Ant Design controls, compact spacing, and warm neutrals when those screens are redesigned. The grayscale images illustrate structure.

### Sign in

![Centered sign-in form with Email and Password](ui-redesign/shadcn/sign-in.png)

Use Ant Design Form, Input, and Button with inline errors. Sign In and Create Account keep their two fields, email and password.

### Workspace

![Workspace sidebar and compact lists of tools and documents](ui-redesign/shadcn/workspace.png)

Use Ant Design Layout, Menu, Button, and Divider. Keep Workspace, Documents, Whiteboard, and LaTeX in the navigation. The document list uses existing data and creation flows. Move navigation into a Drawer on narrow screens.

### Documents

![Document picker beside a centered writing surface with formatting tools](ui-redesign/shadcn/documents.png)

Use Ant Design Input, Modal, Breadcrumb, and Button for search, creation, and formatting. A Drawer holds the picker on narrow screens. Show connection state accurately and use a save label only when persistence is confirmed.

### Whiteboard

![Whiteboard canvas with a compact drawing toolbar and room controls](ui-redesign/shadcn/whiteboard.png)

Use Ant Design Button and Tooltip for drawing tools. Keep room actions above the canvas and move the drawing tools to a reachable horizontal toolbar on narrow screens. Use the shared list and dialog patterns for choosing rooms.

## Implementation

1. Define shared theme tokens with Ant Design ConfigProvider, then apply them to the LaTeX toolbar and panels first.
2. Verify outline navigation, templates, room controls, keyboard shortcuts, mobile tabs, compile errors, and PDF export against the local app. Review the rendered screen before migrating other surfaces.
3. Apply the accepted theme to Workspace and Sign In, then to Documents and Whiteboard. Keep the existing document logic, CodeMirror, preview, Konva canvas, browser sessions, direct links, APIs, and WebSocket behavior.
4. Remove old styling after its last use. Run the production build and test all covered flows locally.

See the [implementation checklist](todo.md) for dependencies and acceptance criteria.

## Review criteria

- Test LaTeX first at 1440 px, 390 px, and 200% zoom. Toolbar actions, outline, source, and preview remain reachable. Switching views preserves the draft and the last preview.
- Check keyboard navigation, visible focus, reduced motion, dialog dismissal, and accessible names for icon controls.
- Verify sign-in and reload, document creation and direct links, whiteboard updates across two sessions, and LaTeX preview and PDF export. Run npm run build from frontend/.

## Approval

Review the refined LaTeX direction and start there once the design is approved.

<details>
<summary>ImageGen prompt for the revised LaTeX concept</summary>

Use case: ui-mockup. Edit the attached original LaTeX Editor concept into a restrained, production-realistic LaTeX workstation. Preserve its warm gray/ivory surfaces, dark spruce primary button, generous Source and Preview panes, slim Outline and white paper preview. Keep the recognizable three-column composition and 'Measuring the Orbit' typeset title. Make the chrome feel like native professional desktop software built with existing Ant Design Buttons, Typography, and Tabs: shorter single toolbar ~56px tall, compact regular sans headings, thin straight panel dividers and square-ish corners (6px), clear spacing, practical density. Remove the large logo and repeated brand in the toolbar; use exactly '← Workspace' and 'LaTeX Editor' at left and compact 'Templates', 'Join room', dark spruce 'Compile', and outline 'Export PDF' on right. Keep all other labels only to 'Outline', 'Source', and 'Preview'. Outline contains Introduction and Method. Use cream unused preview margin and crisp white typeset page, monospaced source with line numbers. Source and preview should show the same example article, with the central expression r = GM/v^2; sample content is secondary. No full-height app navigation, illustration, mascot, promotional copy, gradient, glass, oversized titles or floating controls. Straight flat 3:2 desktop viewport screenshot. Do not add new product features. Strong alignment and compact controls at plausible real-web-app scale.

</details>
