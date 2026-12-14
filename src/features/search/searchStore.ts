import { create } from "zustand";
import { api, fsErrorMessage } from "../../lib/api";
import type { SearchResults, SymbolHit, TextMatch, TextOptions } from "../../types/index";

const DEBOUNCE_MS = 250;

export type SearchMode = "text" | "symbols";

interface SearchData {
  query: string;
  mode: SearchMode;
  opts: TextOptions;
  text: SearchResults<TextMatch> | null;
  symbols: SearchResults<SymbolHit> | null;
  searching: boolean;
  error: string | null;
}

interface SearchState extends SearchData {
  setQuery: (q: string) => void;
  setMode: (m: SearchMode) => void;
  toggleOption: (key: keyof TextOptions) => void;
  run: () => Promise<void>;
}

export const initialSearchState: SearchData = {
  query: "",
  mode: "text",
  opts: { regex: false, caseSensitive: false },
  text: null,
  symbols: null,
  searching: false,
  error: null,
};

// Typing waits for a pause before searching, and a search that finishes after a newer one has
// started is thrown away (`seq` numbers the searches).
let timer: ReturnType<typeof setTimeout> | undefined;
let seq = 0;

export const useSearch = create<SearchState>((set, get) => ({
  ...initialSearchState,

  setQuery: (query) => {
    set({ query });
    clearTimeout(timer);
    timer = setTimeout(() => void get().run(), DEBOUNCE_MS);
  },

  setMode: (mode) => {
    clearTimeout(timer);
    set({ mode, text: null, symbols: null, error: null });
    void get().run();
  },

  toggleOption: (key) => {
    clearTimeout(timer);
    set((s) => ({ opts: { ...s.opts, [key]: !s.opts[key] } }));
    void get().run();
  },

  run: async () => {
    clearTimeout(timer);
    const { query, mode, opts } = get();
    const mine = ++seq;
    if (!query.trim()) {
      set({ text: null, symbols: null, searching: false, error: null });
      return;
    }
    set({ searching: true, error: null });
    try {
      if (mode === "text") {
        const text = await api.searchText(query, opts);
        if (mine === seq) set({ text, symbols: null, searching: false });
      } else {
        const symbols = await api.searchSymbols(query);
        if (mine === seq) set({ symbols, text: null, searching: false });
      }
    } catch (e) {
      if (mine === seq) set({ text: null, symbols: null, searching: false, error: fsErrorMessage(e) });
    }
  },
}));

/** Back to the initial state, cancelling any pending or running search (used by tests). */
export function resetSearch() {
  clearTimeout(timer);
  seq++;
  useSearch.setState({ ...initialSearchState });
}
