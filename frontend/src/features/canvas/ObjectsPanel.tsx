import { useState } from 'react';
import { Button, Drawer, Input, List, Space } from 'antd';
import { ArrowDownOutlined, ArrowLeftOutlined, ArrowRightOutlined, ArrowUpOutlined, DeleteOutlined } from '@ant-design/icons';
import { describeShape, type BoardShape } from './geometry';

const STEP = 20;

type Props = {
  open: boolean;
  onClose: () => void;
  elements: BoardShape[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  onAdd: (kind: 'Rectangle' | 'Ellipse' | 'Text', content?: string) => void;
  onMove: (id: string, dx: number, dy: number) => void;
  onRemove: (id: string) => void;
};

const MOVES = [
  { name: 'left', icon: <ArrowLeftOutlined />, dx: -STEP, dy: 0 },
  { name: 'up', icon: <ArrowUpOutlined />, dx: 0, dy: -STEP },
  { name: 'down', icon: <ArrowDownOutlined />, dx: 0, dy: STEP },
  { name: 'right', icon: <ArrowRightOutlined />, dx: STEP, dy: 0 },
];

/** The drawing as a list, so that it can be read and changed without a pointer. */
export function ObjectsPanel({ open, onClose, elements, selectedId, onSelect, onAdd, onMove, onRemove }: Props) {
  const [text, setText] = useState('');

  const addText = () => {
    if (!text.trim()) return;
    onAdd('Text', text.trim());
    setText('');
  };

  return (
    <Drawer title="Objects on the board" placement="right" width={360} open={open} onClose={onClose}>
      <Space wrap style={{ marginBottom: 12 }}>
        <Button onClick={() => onAdd('Rectangle')}>Add rectangle</Button>
        <Button onClick={() => onAdd('Ellipse')}>Add ellipse</Button>
      </Space>
      <Space.Compact style={{ width: '100%', marginBottom: 12 }}>
        <Input
          aria-label="Text of a new label"
          placeholder="Text of a new label"
          value={text}
          maxLength={500}
          onChange={(event) => setText(event.target.value)}
          onPressEnter={addText}
        />
        <Button onClick={addText} disabled={!text.trim()}>Add text</Button>
      </Space.Compact>

      <List
        dataSource={elements}
        rowKey={(shape) => shape.id}
        locale={{ emptyText: 'The board is empty.' }}
        renderItem={(shape) => {
          const name = describeShape(shape);
          return (
            <List.Item className="objects-item">
              <Button type="link" aria-pressed={shape.id === selectedId} onClick={() => onSelect(shape.id)}>
                {name}
              </Button>
              <Space size={2}>
                {MOVES.map((move) => (
                  <Button key={move.name} type="text" size="small" icon={move.icon}
                    aria-label={`Move ${name} ${move.name}`} onClick={() => onMove(shape.id, move.dx, move.dy)} />
                ))}
                <Button type="text" size="small" danger icon={<DeleteOutlined />}
                  aria-label={`Delete ${name}`} onClick={() => onRemove(shape.id)} />
              </Space>
            </List.Item>
          );
        }}
      />
    </Drawer>
  );
}
