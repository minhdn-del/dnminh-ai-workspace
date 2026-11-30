import { aiBrowserService } from '../services/aiBrowserService';
import { createAiBrowserStore } from './createAiBrowserStore';

export const useAiBrowserStore = createAiBrowserStore(aiBrowserService);
