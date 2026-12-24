import { Glyph } from "../icons";
import "./filters.css";
import { type Filtering, labelOf, nameOf, type Sort, sorts } from "./filters";

/** Goes in the row with the search box. */
export function SearchTools({ filtering }: { filtering: Filtering }) {
  const { count, filter, open } = filtering;
  return (
    <>
      <select
        aria-label="Sort by"
        value={filter.sort ?? ""}
        onChange={(e) => filtering.setSort((e.target.value || null) as Sort | null)}
      >
        {Object.entries(sorts).map(([sort, label]) => (
          <option key={sort} value={sort}>
            {label}
          </option>
        ))}
      </select>
      <button aria-expanded={open} onClick={() => filtering.setOpen(!open)}>
        <Glyph name="filter" />
        {count ? `Filters (${count})` : "Filters"}
      </button>
    </>
  );
}

/** Goes below that row. */
export function FilterChoices({ filtering }: { filtering: Filtering }) {
  const { chosen, count, open } = filtering;
  if (!open) return null;
  return (
    <section className="filters" aria-label="Filters">
      {filtering.groups.map((group) => (
        <div key={group.title} role="group" aria-label={group.title}>
          <h3>{group.title}</h3>
          <div className="chips">
            {group.choices.map((choice) => {
              const name = nameOf(choice);
              return (
                <button
                  key={name}
                  aria-pressed={chosen.has(name)}
                  onClick={() => filtering.toggle(name)}
                >
                  {labelOf(choice)}
                </button>
              );
            })}
          </div>
        </div>
      ))}
      {count > 0 && (
        <button className="quiet" onClick={filtering.clear}>
          Clear filters
        </button>
      )}
    </section>
  );
}
