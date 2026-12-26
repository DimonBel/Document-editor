import { Spin } from 'antd';
import { Collaboration } from '@tiptap/extension-collaboration';
import { CollaborationCaret } from '@tiptap/extension-collaboration-caret';
import { Placeholder } from '@tiptap/extensions';
import { EditorContent, useEditor } from '@tiptap/react';
import { useEffect } from 'react';
import type { CollabSession } from '../../../core/collab/useCollabSession';
import { presenceUser } from '../../../core/collab/presence';
import { DocumentToolbar } from './DocumentToolbar';
import { CONTENT_FIELD, contentExtensions } from './extensions';
import { keepTextInEmptyBlocks } from './textInEmptyBlocks';
import { useLegacyImport } from './useLegacyImport';

type Props = {
  session: CollabSession;
  synced: boolean;
  email: string;
};

function Editor({ session, email }: Omit<Props, 'synced'>) {
  const editor = useEditor({
    extensions: [
      ...contentExtensions,
      Placeholder.configure({ placeholder: 'Start typing your document...' }),
      Collaboration.configure({ document: session.doc, field: CONTENT_FIELD }),
      CollaborationCaret.configure({ provider: session.provider, user: presenceUser(email) }),
    ],
    editorProps: {
      attributes: {
        class: 'doc-editor-content',
        role: 'textbox',
        'aria-multiline': 'true',
        'aria-label': 'Document text',
      },
    },
  });

  useEffect(() => {
    if (!editor) return;
    return keepTextInEmptyBlocks(session.doc, (name) => editor.schema.nodes[name]?.isTextblock ?? false);
  }, [editor, session.doc]);

  return (
    <>
      <DocumentToolbar editor={editor} />
      <div className="doc-editor-container">
        <div className="doc-editor-paper">
          <EditorContent editor={editor} />
        </div>
      </div>
    </>
  );
}

/** Mounted once per document: give it `key={session.id}`. */
export function DocumentEditor({ session, synced, email }: Props) {
  const ready = useLegacyImport(session, synced);
  if (!ready) return <DocumentLoading />;
  return <Editor session={session} email={email} />;
}

export function DocumentLoading() {
  return (
    <div className="doc-editor-container" role="status" aria-label="Loading document">
      <Spin />
    </div>
  );
}
