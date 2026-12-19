import { memo } from "react";
import { ChevronDown } from "lucide-react";
import {
  TraitSelectOption,
  useTraitSelectController,
} from "../../controllers/useTraitSelectController";

interface TraitSelectProps {
  value: string;
  options: TraitSelectOption[];
  placeholder?: string;
  onChange: (value: string) => void;
}

/**
 * In-DOM searchable dropdown that avoids Windows WebView2 native `<select>` HWND popups,
 * eliminating DWM/MPO scroll lag when hardware-accelerated video is playing in a browser.
 */
export const TraitSelect = memo(function TraitSelect({
  value,
  options,
  placeholder = "Filter...",
  onChange,
}: TraitSelectProps) {
  const c = useTraitSelectController({ value, options, onChange });

  return (
    <div className="trait-select" ref={c.containerRef}>
      <button
        type="button"
        className={`select trait-select-trigger ${c.open ? "open" : ""}`}
        onClick={c.toggleOpen}
        aria-expanded={c.open}
      >
        <span className="trait-select-label">{c.selectedLabel}</span>
        <ChevronDown size={14} className="trait-select-chevron" />
      </button>

      {c.open && (
        <div className="trait-select-menu" role="listbox">
          <div className="trait-select-search">
            <input
              ref={c.inputRef}
              type="text"
              className="input trait-select-input"
              placeholder={placeholder}
              value={c.filter}
              onChange={(e) => c.setFilter(e.target.value)}
            />
          </div>
          <div className="trait-select-list">
            {c.filteredOptions.length === 0 ? (
              <div className="trait-select-empty">No matches</div>
            ) : (
              c.filteredOptions.map((opt) => (
                <button
                  key={`${opt.value}-${opt.label}`}
                  type="button"
                  role="option"
                  aria-selected={opt.value === value}
                  className={`trait-select-option ${opt.value === value ? "active" : ""}`}
                  onClick={() => c.handleSelect(opt.value)}
                >
                  {opt.label}
                </button>
              ))
            )}
          </div>
        </div>
      )}
    </div>
  );
});
