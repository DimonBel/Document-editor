import { Button, Tooltip } from 'antd';
import { ExpandOutlined, MinusOutlined, PlusOutlined } from '@ant-design/icons';

type Props = {
  scale: number;
  onZoom: (factor: number) => void;
  onReset: () => void;
  onFit: () => void;
};

export function ZoomControls({ scale, onZoom, onReset, onFit }: Props) {
  return (
    <div className="zoom-controls" role="group" aria-label="Zoom">
      <Button type="text" icon={<MinusOutlined />} aria-label="Zoom out" onClick={() => onZoom(1 / 1.25)} />
      <Tooltip title="Back to 100%">
        <Button type="text" onClick={onReset} aria-label={`Zoom ${Math.round(scale * 100)}%, back to 100%`}>
          {Math.round(scale * 100)}%
        </Button>
      </Tooltip>
      <Button type="text" icon={<PlusOutlined />} aria-label="Zoom in" onClick={() => onZoom(1.25)} />
      <Tooltip title="Show the whole drawing">
        <Button type="text" icon={<ExpandOutlined />} aria-label="Show the whole drawing" onClick={onFit} />
      </Tooltip>
    </div>
  );
}
