import { create } from 'zustand';
import type { SponsorModuleState } from '../types/sponsor';

const state: SponsorModuleState = { sponsorModule: null };

export const useSponsorStore = create<{
  state: SponsorModuleState;
  fetchState: () => Promise<SponsorModuleState>;
}>(() => ({
  state,
  fetchState: async () => state,
}));
