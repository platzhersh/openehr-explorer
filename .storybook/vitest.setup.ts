import { setProjectAnnotations } from "@storybook/vue3-vite";
import * as a11yAddonAnnotations from "@storybook/addon-a11y/preview";
import * as projectAnnotations from "./preview";

// Apply the same global decorators/parameters as the Storybook UI (router, CSS, a11y).
setProjectAnnotations([a11yAddonAnnotations, projectAnnotations]);
