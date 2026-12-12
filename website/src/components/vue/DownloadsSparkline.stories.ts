import type { Meta, StoryObj } from "@storybook/vue3-vite";
import { onUnmounted } from "vue";
import DownloadsSparkline from "./DownloadsSparkline.vue";

const meta: Meta<typeof DownloadsSparkline> = {
  title: "Website/DownloadsSparkline",
  component: DownloadsSparkline,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Fetches the live downloads-history JSON from the repo's `data` branch on mount, same as production — there's nothing to control via args, and the `Default` story stays hidden until that fetch resolves with more than 3 days of history (or renders nothing if it's offline/unavailable, which is the common case in Storybook). `Populated` stubs the fetch with canned history so the rendered sparkline itself is visible here too.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof DownloadsSparkline>;

export const Default: Story = {};

// A fortnight of steadily climbing totals (the old all-assets format) — enough
// points to clear MIN_POINTS and show a real upward curve.
const MOCK_HISTORY = Array.from({ length: 14 }, (_, i) => ({
  date: `2026-08-${String(i + 1).padStart(2, "0")}`,
  total: 1200 + i * 35 + (i % 3 === 0 ? 15 : 0), // slight wobble, not a perfectly straight line
}));

// Old totals-only snapshots followed by installers-only ones: the old part is
// rescaled to join up at the switch and the footnote appears.
const MOCK_MIXED_HISTORY = [
  ...MOCK_HISTORY,
  ...Array.from({ length: 6 }, (_, i) => ({
    date: `2026-08-${String(i + 15).padStart(2, "0")}`,
    total: 1700 + i * 40,
    installers: 700 + i * 15,
  })),
];

function stubHistory(history: unknown[]) {
  return () => ({
    components: { DownloadsSparkline },
    setup() {
      const originalFetch = window.fetch;
      window.fetch = () => Promise.resolve(new Response(JSON.stringify(history), { status: 200 }));
      onUnmounted(() => {
        window.fetch = originalFetch;
      });
    },
    template: "<DownloadsSparkline />",
  });
}

export const Populated: Story = { render: stubHistory(MOCK_HISTORY) };

export const WithInstallersSwitch: Story = {
  render: stubHistory(MOCK_MIXED_HISTORY),
  parameters: {
    docs: {
      description: {
        story:
          "History that switches from all-assets totals to installers-only counts: earlier points are rescaled so the curve joins up, and a small footnote explains it.",
      },
    },
  },
};
