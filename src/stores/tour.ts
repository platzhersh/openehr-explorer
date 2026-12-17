import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import { useSettingsStore } from "./settings";
import { APP_INTRO_TOUR_ID, getTourById, getTourForRoute, type Tour } from "../lib/tours";

/**
 * Drives the route-aware feature tour overlay (`FeatureTourOverlay.vue`).
 * See PRD-0018.
 *
 * A tour is auto-started once per route (via `maybeAutoStart`), once at
 * launch for the app-wide intro (via `maybeAutoStartIntro`), or replayed on
 * demand (via `start`, which ignores the completion gate — a deliberate
 * replay should always work). Both auto-start paths are gated on the
 * `tours_enabled` setting and the tour not already being in
 * `completed_tours`.
 */
export const useTourStore = defineStore("tour", () => {
  const settingsStore = useSettingsStore();

  const activeTourId = ref<string | null>(null);
  const stepIndex = ref(0);
  /** True while the one-time "show tours?" question is waiting for an answer. */
  const preferencePending = ref(false);
  /**
   * A tours answer that could not be saved ("Continue without saving"). Kept out
   * of the stored settings on purpose: every settings save writes the whole
   * object, which would otherwise persist it behind the user's back.
   */
  const sessionToursEnabled = ref<boolean | null>(null);
  /** Effective tours setting: the session-only answer, else the stored one. */
  const toursEnabled = computed(
    () => sessionToursEnabled.value ?? settingsStore.settings.tours_enabled,
  );
  // A stored change (Settings toggle, or a retried save) supersedes the session answer.
  watch(
    () => settingsStore.settings.tours_enabled,
    () => {
      sessionToursEnabled.value = null;
    },
  );

  const activeTour = computed<Tour | null>(() =>
    activeTourId.value ? (getTourById(activeTourId.value) ?? null) : null,
  );
  const activeStep = computed(() => activeTour.value?.steps[stepIndex.value] ?? null);
  const isFirstStep = computed(() => stepIndex.value === 0);
  const isLastStep = computed(
    () => !!activeTour.value && stepIndex.value === activeTour.value.steps.length - 1,
  );

  function isCompleted(tourId: string): boolean {
    return settingsStore.settings.completed_tours.includes(tourId);
  }

  /**
   * Before the first auto-start, ask once whether the user wants tours at all
   * (so experts answer a single question instead of dismissing every screen's
   * tour). Returns true while that question is pending.
   */
  function needsPreference(): boolean {
    if (settingsStore.settings.tours_preference_asked || sessionToursEnabled.value !== null)
      return false;
    preferencePending.value = true;
    return true;
  }

  /**
   * Persist the answer; returns whether tours are now on. If saving fails the
   * error propagates and the question stays pending, so the choice is never
   * silently dropped.
   */
  async function answerPreference(enabled: boolean): Promise<boolean> {
    await settingsStore.saveSettings({
      ...settingsStore.settings,
      tours_enabled: enabled,
      tours_preference_asked: true,
    });
    sessionToursEnabled.value = null;
    preferencePending.value = false;
    return enabled;
  }

  /**
   * Apply the answer for this session only, when it can't be saved (e.g. the
   * settings file isn't writable). Keeps the user from being blocked by the
   * question; it is asked again on the next launch because nothing was stored.
   */
  function answerPreferenceForSession(enabled: boolean) {
    sessionToursEnabled.value = enabled;
    preferencePending.value = false;
  }

  /** Auto-start entry point — called on navigation. Respects user preferences. */
  function maybeAutoStart(routeName: string | null | undefined) {
    if (activeTourId.value) return; // never interrupt an in-progress tour
    if (!toursEnabled.value) return;
    if (needsPreference()) return;
    const tour = getTourForRoute(routeName);
    if (!tour || isCompleted(tour.id)) return;
    start(tour.id);
  }

  /** Explicit start — used by the manual "Take a tour" trigger and What's New links. Ignores completion state. */
  function start(tourId: string) {
    if (!getTourById(tourId)) return;
    activeTourId.value = tourId;
    stepIndex.value = 0;
  }

  /**
   * Auto-start entry point for the app-wide intro tour — called once at
   * launch, before any route-aware tour gets a turn. Unlike `maybeAutoStart`,
   * this isn't triggered by navigation: the intro's steps target sidebar/
   * inspector chrome that's mounted globally regardless of route, so there's
   * no per-screen "arrived here" event to hang it off of.
   *
   * Returns true if the intro tour is (now, or already) occupying the
   * overlay, so `App.vue` knows to skip trying to also start a route tour.
   */
  function maybeAutoStartIntro(): boolean {
    if (activeTourId.value) return true; // never interrupt an in-progress tour
    if (!toursEnabled.value) return false;
    if (needsPreference()) return true; // the question is up; no route tour behind it
    if (isCompleted(APP_INTRO_TOUR_ID)) return false;
    start(APP_INTRO_TOUR_ID);
    return true;
  }

  function next() {
    if (!activeTour.value) return;
    if (isLastStep.value) {
      void finish();
    } else {
      stepIndex.value += 1;
    }
  }

  function prev() {
    if (stepIndex.value > 0) stepIndex.value -= 1;
  }

  /** Advance past a step whose target element never appeared in the DOM. */
  function skipStep() {
    next();
  }

  async function finish() {
    try {
      if (activeTourId.value) await markCompleted(activeTourId.value);
    } finally {
      // Always close, even if persisting completion failed — otherwise a
      // save error (e.g. disk write failure) leaves the overlay stuck open
      // with its dismiss controls just retrying the same failing save.
      close();
    }
  }

  // Skipping and finishing a tour behave identically (see PRD-0018): either
  // way the user has seen enough, so both mark the tour completed. Kept as
  // a separate exported name from `finish` for call-site clarity.
  const skipTour = finish;

  function close() {
    activeTourId.value = null;
    stepIndex.value = 0;
  }

  async function markCompleted(tourId: string) {
    if (isCompleted(tourId)) return;
    await settingsStore.saveSettings({
      ...settingsStore.settings,
      completed_tours: [...settingsStore.settings.completed_tours, tourId],
    });
  }

  /** "Replay all tours" in Settings — clears completion state so every tour auto-starts again. */
  async function resetAllTours() {
    await settingsStore.saveSettings({
      ...settingsStore.settings,
      completed_tours: [],
    });
  }

  return {
    activeTourId,
    activeTour,
    activeStep,
    stepIndex,
    preferencePending,
    toursEnabled,
    answerPreference,
    answerPreferenceForSession,
    isFirstStep,
    isLastStep,
    isCompleted,
    maybeAutoStart,
    maybeAutoStartIntro,
    start,
    next,
    prev,
    skipStep,
    finish,
    skipTour,
    close,
    resetAllTours,
  };
});
