import React, { useEffect } from 'react';
import { Tooltip, Slider, ColorPicker, Divider, Button, Popconfirm } from 'antd';
import {
  EditOutlined,
  BorderOutlined,
  RadiusUprightOutlined,
  FontSizeOutlined,
  ClearOutlined,
  DeleteOutlined,
  UndoOutlined,
  RedoOutlined,
  SelectOutlined,
  DragOutlined,
  UnorderedListOutlined,
} from '@ant-design/icons';
import { useCanvasStore } from '../../store/canvasStore';
import { KEYBOARD_MAP } from '../canvas/tools/registry';
import { ToolType } from '../../types';
import '../../styles/toolbar.css';

const TOOLS: { key: ToolType; label: string; shortcut: string; icon: React.ReactNode }[] = [
  { key: 'select', label: 'Select and move', shortcut: 'V', icon: <SelectOutlined /> },
  { key: 'hand', label: 'Pan', shortcut: 'H', icon: <DragOutlined /> },
  { key: 'freehand', label: 'Freehand', shortcut: 'F', icon: <EditOutlined /> },
  { key: 'rectangle', label: 'Rectangle', shortcut: 'R', icon: <BorderOutlined /> },
  { key: 'ellipse', label: 'Ellipse', shortcut: 'E', icon: <RadiusUprightOutlined /> },
  { key: 'text', label: 'Text', shortcut: 'T', icon: <FontSizeOutlined /> },
  { key: 'eraser', label: 'Eraser', shortcut: 'X', icon: <ClearOutlined /> },
];

interface ToolbarProps {
  canUndo: boolean;
  canRedo: boolean;
  canClear: boolean;
  onUndo: () => void;
  onRedo: () => void;
  onClear: () => void;
  onShowObjects: () => void;
}

export function Toolbar({ canUndo, canRedo, canClear, onUndo, onRedo, onClear, onShowObjects }: ToolbarProps) {
  const {
    activeTool, setActiveTool,
    strokeColor, setStrokeColor,
    fillColor, setFillColor,
    strokeWidth, setStrokeWidth,
  } = useCanvasStore();

  const showFill = activeTool === 'rectangle' || activeTool === 'ellipse';

  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      if (e.target instanceof Element && e.target.closest('input, textarea, [contenteditable], .ant-modal')) return;
      const key = e.key.toLowerCase();
      if (e.ctrlKey || e.metaKey) {
        if (key === 'z' && !e.shiftKey) onUndo();
        else if (key === 'y' || (key === 'z' && e.shiftKey)) onRedo();
        else return;
        e.preventDefault();
        return;
      }
      if (e.altKey) return;
      const tool = KEYBOARD_MAP[e.key.toLowerCase()];
      if (tool) setActiveTool(tool);
    };
    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  }, [setActiveTool, onUndo, onRedo]);

  return (
    <div className="toolbar" role="toolbar" aria-label="Drawing tools">
      <div className="toolbar__group">
        {TOOLS.map(({ key, label, shortcut, icon }) => (
          <Tooltip key={key} title={`${label} (${shortcut})`} placement="bottom">
            <Button
              className={`toolbar__btn${activeTool === key ? ' toolbar__btn--active' : ''}`}
              icon={icon}
              onClick={() => setActiveTool(key)}
              aria-label={`${label} (${shortcut})`}
              aria-pressed={activeTool === key}
            />
          </Tooltip>
        ))}
      </div>

      <Divider type="vertical" className="toolbar__divider" />

      <div className="toolbar__group">
        <Tooltip title="Undo (Ctrl+Z)" placement="bottom">
          <Button className="toolbar__btn" icon={<UndoOutlined />} aria-label="Undo"
            disabled={!canUndo} onClick={onUndo} />
        </Tooltip>
        <Tooltip title="Redo (Ctrl+Y)" placement="bottom">
          <Button className="toolbar__btn" icon={<RedoOutlined />} aria-label="Redo"
            disabled={!canRedo} onClick={onRedo} />
        </Tooltip>
        <Popconfirm title="Clear the whole board?" description="Everyone in the room will see it. You can undo."
          okText="Clear" onConfirm={onClear} disabled={!canClear}>
          <Button className="toolbar__btn" icon={<DeleteOutlined />} aria-label="Clear board" disabled={!canClear} />
        </Popconfirm>
        <Tooltip title="Objects on the board" placement="bottom">
          <Button className="toolbar__btn" icon={<UnorderedListOutlined />} aria-label="Objects"
            onClick={onShowObjects} />
        </Tooltip>
      </div>

      <Divider type="vertical" className="toolbar__divider" />

      <div className="toolbar__group">
        <Tooltip title="Stroke colour" placement="bottom">
          <div className="toolbar__color-wrap">
            <span className="toolbar__color-label">Stroke</span>
            <ColorPicker
              value={strokeColor}
              onChange={(c) => setStrokeColor(c.toHexString())}
              size="small"
            />
          </div>
        </Tooltip>

        {showFill && (
          <Tooltip title="Fill colour" placement="bottom">
            <div className="toolbar__color-wrap">
              <span className="toolbar__color-label">Fill</span>
              <ColorPicker
                value={fillColor === 'transparent' ? null : fillColor}
                onChange={(c) => setFillColor(c.toHexString())}
                allowClear
                onClear={() => setFillColor('transparent')}
                size="small"
                aria-label="Fill colour"
              />
            </div>
          </Tooltip>
        )}
      </div>

      <Divider type="vertical" className="toolbar__divider" />

      <div className="toolbar__group toolbar__group--slider">
        <span className="toolbar__slider-label">Width&nbsp;{strokeWidth}px</span>
        <Slider
          min={1}
          max={40}
          value={strokeWidth}
          onChange={setStrokeWidth}
          ariaLabelForHandle="Stroke width"
          tooltip={{ formatter: (v) => `${v}px` }}
          style={{ width: 96 }}
        />
      </div>
    </div>
  );
}