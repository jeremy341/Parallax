// The standalone server needs the built browser files beside it, and the licences go with the fonts.
import { cpSync } from "node:fs";

cpSync(".next/static", ".next/standalone/.next/static", { recursive: true });
cpSync("licenses", ".next/standalone/licenses", { recursive: true });
