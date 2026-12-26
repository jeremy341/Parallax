export type FieldName = 'orange' | 'ink' | 'light' | 'night' | 'clear';

/** Which way the mark's extrusion falls, in logo units. Both 0 is the flat logo. */
export type StagePose = { leanX?: number; leanY?: number };

export type StageOrigin = Element | { x: number; y: number } | null;

export type Stage = {
  set(
    next: StagePose & { field?: FieldName; slot?: Element | null; units?: number; travel?: boolean; pulse?: boolean; origin?: StageOrigin }
  ): void;
  ring(origin?: StageOrigin): void;
  celebrate(): void;
  destroy(): void;
};

export function mountStage(
  host: HTMLElement,
  options: StagePose & { canvas: HTMLCanvasElement; slot?: Element | null; field?: FieldName; intro?: boolean }
): Stage;
