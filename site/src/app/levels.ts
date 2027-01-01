// Focus stretches (GET /api/app/focus): their shape.
export interface Focus {
  longest: { date: string; seconds: number; project: string }[];
  over_25_min: number;
  average_over_25_min_s: number | null;
}
