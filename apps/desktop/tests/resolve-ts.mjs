// The app's modules import each other without an extension (the bundler resolves it). This teaches Node the same.
import { registerHooks } from 'node:module';

registerHooks({
	resolve(specifier, context, nextResolve) {
		try {
			return nextResolve(specifier, context);
		} catch (error) {
			if (!specifier.startsWith('.')) throw error;
			return nextResolve(`${specifier}.ts`, context);
		}
	}
});
