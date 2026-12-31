<script setup lang="ts">
import uPlot from "uplot";
import "uplot/dist/uPlot.min.css";
import {
  computed,
  onBeforeUnmount,
  onMounted,
  ref,
  useTemplateRef,
  watch,
} from "vue";
import {
  nearestValue,
  shortDate,
  trendRange,
  trendTicks,
  type Trend,
  type TrendRange,
} from "../stats/trends";
import { hideTip, showTip } from "./tip";

const HEIGHT = 170;

const props = defineProps<{
  title: string;
  /** What a value is called in the table and the tooltip, such as "WPM". */
  name: string;
  /** Written right after a number, such as "%". */
  suffix: string;
  trend: Trend;
  /** A second line over the same days, dashed, so that it is not told apart by colour alone. */
  second?: { name: string; trend: Trend };
  /** The ends of the y axis, when whole multiples of 5 around the values do not suit them. */
  range?: TrendRange;
  ceiling?: number;
  /** How a point of the x axis is written. Dates by default; the fatigue curve has minutes. */
  label?: (date: string) => string;
  /** The heading of the first column of the table. */
  column?: string;
}>();

const labelOf = (date: string) => (props.label ?? shortDate)(date);

const plot = useTemplateRef<HTMLElement>("plot");
const reading = ref("");
const lines = computed(() =>
  props.second
    ? [
        { name: props.name, trend: props.trend },
        { name: props.second.name, trend: props.second.trend },
      ]
    : [{ name: props.name, trend: props.trend }],
);
const trends = computed(() => lines.value.map((line) => line.trend));
const rows = computed(() =>
  props.trend.dates
    .map((date, index) => ({
      date: labelOf(date),
      values: trends.value.map((trend) => trend.values[index] ?? null),
    }))
    .filter((row) => row.values.some((value) => value !== null))
    .map(({ date, values }) => ({
      date,
      values: values.map((value) => (value === null ? "—" : text(value))),
    })),
);

let chart: uPlot | null = null;
let drawn: TrendRange = { min: 0, max: 100 };
let active = -1;

function text(value: number): string {
  const digits = value.toFixed(value >= 100 ? 0 : 1).replace("-", "−");
  return `${digits}${props.suffix}`;
}

function scaleRange(): TrendRange {
  return props.range ?? trendRange(props.trend, props.ceiling);
}

/** The canvas cannot read CSS variables, so the colours are looked up and kept for the theme. */
function readPalette() {
  const style = getComputedStyle(document.documentElement);
  const token = (name: string) => style.getPropertyValue(name).trim();
  return {
    lines: [token("--color-chart-1"), token("--color-chart-2")],
    grid: token("--color-chart-grid"),
    muted: token("--color-muted"),
    ink: token("--color-ink"),
    paper: token("--color-paper"),
    font: token("--font-ui"),
  };
}
let palette = readPalette();

function lastValueIndex(trend: Trend): number {
  let last = trend.values.length - 1;
  while (last >= 0 && trend.values[last] === null) {
    last -= 1;
  }
  return last;
}

/** The last value of each line stays readable without any pointer. */
function drawLastValues(u: uPlot): void {
  const scale = uPlot.pxRatio;
  const { ctx } = u;
  const ends = trends.value.flatMap((trend, line) => {
    const index = lastValueIndex(trend);
    if (index < 0) {
      return [];
    }
    const value = trend.values[index] as number;
    const x = u.valToPos(index, "x", true);
    const y = u.valToPos(value, "y", true);
    return [{ line, value, x, y, textY: y }];
  });
  // Two lines that end close together would write their numbers over each other.
  const [upper, lower] = [...ends].sort((a, b) => a.y - b.y);
  if (lower !== undefined && lower.y - upper.y < 14 * scale) {
    const middle = (upper.y + lower.y) / 2;
    upper.textY = middle - 7 * scale;
    lower.textY = middle + 7 * scale;
  }
  ctx.save();
  ctx.lineWidth = 2 * scale;
  ctx.font = `500 ${12 * scale}px ${palette.font}`;
  ctx.textAlign = "left";
  ctx.textBaseline = "middle";
  for (const { line, value, x, y, textY } of ends) {
    ctx.beginPath();
    ctx.arc(x, y, 4 * scale, 0, 2 * Math.PI);
    ctx.fillStyle = palette.lines[line];
    ctx.strokeStyle = palette.paper;
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = palette.ink;
    ctx.fillText(
      props.range ? text(value) : String(Math.round(value)),
      x + 8 * scale,
      textY,
    );
  }
  ctx.restore();
}

/** The highest value of a day, where its tooltip and the cursor stand. */
function topAt(index: number): number {
  const values = trends.value.map((trend) => trend.values[index]);
  return Math.max(...values.filter((value) => value !== null));
}

function readCursor(u: uPlot): void {
  const { idx } = u.cursor;
  const index =
    idx === null || idx === undefined ? -1 : nearestValue(trends.value, idx);
  if (index < 0) {
    hideTip();
    reading.value = "";
    return;
  }
  const date = labelOf(props.trend.dates[index]);
  const parts = lines.value.flatMap(({ name, trend }) => {
    const value = trend.values[index];
    return value === null ? [] : [`${text(value)} ${name}`];
  });
  const box = u.over.getBoundingClientRect();
  showTip(
    [date, ...parts].join("\n"),
    box.left + u.valToPos(index, "x"),
    box.top + u.valToPos(topAt(index), "y"),
  );
  reading.value = `${date}: ${parts.join(", ")}`;
}

function data(): uPlot.AlignedData {
  return [
    props.trend.dates.map((_, index) => index),
    ...trends.value.map((trend) => trend.values),
  ];
}

function build(element: HTMLElement): uPlot {
  return new uPlot(
    {
      width: element.clientWidth,
      height: HEIGHT,
      padding: [10, props.range ? 48 : 34, 0, 0],
      legend: { show: false },
      select: { show: false, left: 0, top: 0, width: 0, height: 0 },
      cursor: {
        y: false,
        points: { show: false },
        drag: { x: false, y: false, setScale: false },
      },
      scales: {
        x: {
          time: false,
          range: () => [0, Math.max(1, props.trend.dates.length - 1)],
        },
        y: { range: () => [drawn.min, drawn.max] },
      },
      series: [
        {},
        ...trends.value.map((_, line) => ({
          stroke: () => palette.lines[line],
          width: 2,
          dash: line === 0 ? undefined : [6, 4],
          spanGaps: true,
          points: { show: false },
        })),
      ],
      axes: [
        {
          stroke: () => palette.muted,
          font: `11px ${palette.font}`,
          // Enough air that the first date stays clear of the lowest value on the other axis.
          size: 32,
          gap: 11,
          grid: { show: false },
          ticks: { show: false },
          splits: () => [0, props.trend.dates.length - 1],
          values: (_, splits) =>
            splits.map((index) => labelOf(props.trend.dates[index])),
        },
        {
          stroke: () => palette.muted,
          font: `11px ${palette.font}`,
          size: 32,
          grid: { stroke: () => palette.grid, width: 1 },
          ticks: { show: false },
          splits: () => trendTicks(drawn),
          values: (_, splits) =>
            splits.map((value) => String(value).replace("-", "−")),
        },
      ],
      hooks: { draw: [drawLastValues], setCursor: [readCursor] },
    },
    data(),
    element,
  );
}

function moveTo(index: number): void {
  active = index;
  chart?.setCursor({
    left: chart.valToPos(index, "x"),
    top: chart.valToPos(topAt(index), "y"),
  });
}

function onFocus(): void {
  const last = Math.max(...trends.value.map(lastValueIndex));
  if (last >= 0) {
    moveTo(last);
  }
}

function onBlur(): void {
  chart?.setCursor({ left: -10, top: -10 });
  hideTip();
}

function onKey(event: KeyboardEvent): void {
  const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
  if (step === undefined) {
    return;
  }
  event.preventDefault();
  const days = props.trend.dates.length;
  for (let i = active + step; i >= 0 && i < days; i += step) {
    if (trends.value.some((trend) => trend.values[i] !== null)) {
      moveTo(i);
      return;
    }
  }
}

let resize: ResizeObserver | null = null;
let theme: MutationObserver | null = null;

onMounted(() => {
  const element = plot.value;
  if (element === null) {
    return;
  }
  drawn = scaleRange();
  chart = build(element);
  resize = new ResizeObserver(() => {
    chart?.setSize({ width: element.clientWidth, height: HEIGHT });
  });
  resize.observe(element);
  // Settings set this attribute for the system theme too, so one observer covers both.
  theme = new MutationObserver(() => {
    palette = readPalette();
    chart?.redraw(false);
  });
  theme.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ["data-theme"],
  });
});

watch([() => props.trend, () => props.second], () => {
  drawn = scaleRange();
  active = -1;
  chart?.setData(data());
});

onBeforeUnmount(() => {
  resize?.disconnect();
  theme?.disconnect();
  chart?.destroy();
  chart = null;
  hideTip();
});
</script>

<template>
  <figure class="chart">
    <figcaption class="chart__t">{{ title }}</figcaption>
    <p v-if="second" class="keylines" aria-hidden="true">
      <span v-for="line in lines" :key="line.name" class="keyline">{{
        line.name
      }}</span>
    </p>
    <div
      ref="plot"
      class="chart__plot"
      tabindex="0"
      role="img"
      :aria-label="`${title}, use arrow keys to read values`"
      @focus="onFocus"
      @blur="onBlur"
      @keydown="onKey"
    />
    <span class="visually-hidden" aria-live="polite">{{ reading }}</span>
    <details class="tv">
      <summary>View as table</summary>
      <div class="tbl-scroll">
        <table class="tbl">
          <thead>
            <tr>
              <th>{{ column ?? "Date" }}</th>
              <th v-for="line in lines" :key="line.name" class="n">
                {{ line.name }}
              </th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in rows" :key="row.date">
              <td>{{ row.date }}</td>
              <td v-for="(value, line) in row.values" :key="line" class="n">
                {{ value }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </details>
  </figure>
</template>
