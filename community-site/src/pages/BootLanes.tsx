import { useMemo, useRef, useState, type PointerEvent } from 'react';

type Props = {
  lines: { name: string; bins: number[]; color: string }[];
  selected: number;
  onSeek: (fraction: number) => void;
};

const rowHeight = 42;
const width = 900;
const clamp = (n: number) => Math.min(1, Math.max(0, n));
const calls = (n: number) => `${n.toLocaleString('en-US')} ${n === 1 ? 'call' : 'calls'}`;

export default function BootLanes({ lines, selected, onSeek }: Props) {
  const range = useRef<HTMLInputElement>(null);
  const [focused, setFocused] = useState(false);
  const position = clamp(selected);
  const height = Math.max(1, lines.length) * rowHeight;
  // Keep the scale common to all threads and the bars static while scrubbing.
  const lanes = useMemo(() => {
    const peak = Math.log1p(Math.max(1, ...lines.flatMap(line => line.bins)));
    return lines.map(({ name, bins, color }, row) => {
      const step = width / Math.max(1, bins.length);
      return (
        <g key={name} transform={`translate(0 ${row * rowHeight})`}>
          <line y1={rowHeight - 5} y2={rowHeight - 5} x2={width} stroke="#dce4ec" />
          {bins.map((count, i) => {
            const intensity = Math.log1p(count) / peak;
            const h = count ? 2 + intensity * (rowHeight - 14) : 0;
            return (
              <g key={i}>
                <title>{`${name} · interval ${i + 1} of ${bins.length} · ${calls(count)}`}</title>
                <rect x={step * i} width={step} height={rowHeight} fill="transparent" />
                {count > 0 && <rect x={step * (i + 0.08)} y={rowHeight - 5 - h}
                  width={step * 0.84} height={h} rx={0.65} fill={color}
                  fillOpacity={0.43 + 0.57 * intensity} />}
              </g>
            );
          })}
        </g>
      );
    });
  }, [lines]);

  function seek(event: PointerEvent<SVGSVGElement>) {
    const bounds = event.currentTarget.getBoundingClientRect();
    if (bounds.width > 0) onSeek(clamp((event.clientX - bounds.left) / bounds.width));
  }

  return (
    <div style={{ display: 'grid', gridTemplateColumns: 'clamp(78px, 16%, 112px) minmax(0, 1fr)',
      alignItems: 'center', background: '#fff', color: '#162637', fontVariantNumeric: 'tabular-nums' }}>
      <div>
        {lines.map(({ name, bins, color }) => {
          const total = calls(bins.reduce((sum, n) => sum + n, 0));
          return (
            <div key={name} title={`${name} · ${total}`} style={{ height: rowHeight, display: 'flex',
              flexDirection: 'column', justifyContent: 'center', textAlign: 'left', lineHeight: 1.35 }}>
              <span style={{ fontSize: 12, fontWeight: 600, borderLeft: `3px solid ${color}`, paddingLeft: 5 }}>
                {name}
              </span>
              <span style={{ fontSize: 11, color: '#546779', paddingLeft: 8 }}>{total}</span>
            </div>
          );
        })}
      </div>
      <div style={{ position: 'relative', outline: focused ? '2px solid #2369ab' : undefined,
        outlineOffset: 2, borderRadius: 2 }}>
        <input ref={range} type="range" min={0} max={1} step={0.001} value={position}
          aria-label="Seek through the boot trace" aria-valuetext={`${(position * 100).toFixed(1)}% of boot`}
          onChange={event => onSeek(event.currentTarget.valueAsNumber)}
          onFocus={event => setFocused(event.currentTarget.matches(':focus-visible'))}
          onBlur={() => setFocused(false)}
          style={{ position: 'absolute', inset: 0, width: '100%', height: '100%', margin: 0,
            opacity: 0, pointerEvents: 'none' }} />
        <svg width="100%" height={height} viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none"
          aria-hidden="true" style={{ display: 'block', cursor: 'crosshair', touchAction: 'pan-y' }}
          onPointerDown={event => {
            if (!event.isPrimary || event.button !== 0) return;
            event.currentTarget.setPointerCapture(event.pointerId);
            range.current?.focus({ preventScroll: true });
            seek(event);
          }}
          onPointerMove={event => {
            if (event.currentTarget.hasPointerCapture(event.pointerId)) seek(event);
          }}>
          {Array.from({ length: 11 }, (_, i) => (
            <line key={i} x1={width * i / 10} x2={width * i / 10} y2={height}
              vectorEffect="non-scaling-stroke" stroke="#e9eef3" />
          ))}
          {lanes}
          <line x1={position * width} x2={position * width} y2={height} stroke="#000"
            strokeWidth={2} vectorEffect="non-scaling-stroke" pointerEvents="none" />
        </svg>
      </div>
    </div>
  );
}
