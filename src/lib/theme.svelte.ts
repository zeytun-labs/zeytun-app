export type Theme = "dark" | "light" | "system";

export const THEME_STORAGE_KEY = "zeytun-theme";

function isTheme(value: string | null): value is Theme {
  return value === "dark" || value === "light" || value === "system";
}

class ThemePreference {
  value = $state<Theme>("system");
  ready = $state(false);
  #mediaQuery: MediaQueryList | null = null;

  init() {
    if (typeof window === "undefined" || this.ready) {
      return;
    }

    const storedTheme = localStorage.getItem(THEME_STORAGE_KEY);

    if (isTheme(storedTheme)) {
      this.value = storedTheme;
    }

    this.apply();
    this.ready = true;

    this.#mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");
    this.#mediaQuery.addEventListener("change", this.#handleSystemThemeChange);
  }

  set(value: Theme) {
    this.value = value;
    localStorage.setItem(THEME_STORAGE_KEY, value);
    this.apply();
  }

  apply() {
    const shouldUseDark =
      this.value === "dark" ||
      (this.value === "system" &&
        window.matchMedia("(prefers-color-scheme: dark)").matches);

    document.documentElement.classList.toggle("dark", shouldUseDark);
  }

  #handleSystemThemeChange = () => {
    if (this.value === "system") {
      this.apply();
    }
  };
}

export const themePreference = new ThemePreference();
