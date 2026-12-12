import { useEffect, useState } from "react";
import { api, type LessonChapter } from "./api";
import { Board } from "./Board";
import { IconBack, IconChevron, IconLearn } from "./icons";

export function Learn() {
  const [chapters, setChapters] = useState<LessonChapter[] | null>(null);
  const [active, setActive] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .lessons()
      .then((loaded) => {
        if (!cancelled) setChapters(loaded);
      })
      .catch((err) => {
        if (!cancelled) setError(String(err));
      });
    return () => {
      cancelled = true;
    };
  }, []);

  if (active != null && chapters?.[active]) {
    const chapter = chapters[active];
    return (
      <div className="game-screen">
        <div className="topbar compact">
          <button
            className="icon-btn back"
            onClick={() => setActive(null)}
            aria-label="Back to lessons"
          >
            <IconBack />
          </button>
          <span className="title">Lessons</span>
        </div>
        <div className="screen lesson-chapter">
          <div className="lesson-heading">
            <span className="lesson-kicker">
              Lesson {active + 1} of {chapters.length}
            </span>
            <h1>{chapter.title}</h1>
            <p>{chapter.subtitle}</p>
          </div>

          {chapter.sections.map((section, index) => (
            <div className="card lesson-section" key={section.heading}>
              <div className="lesson-index">{String(index + 1).padStart(2, "0")}</div>
              <h2>{section.heading}</h2>
              <p>{section.body}</p>
              {section.fen && (
                <div className="lesson-board">
                  <Board
                    fen={section.fen}
                    flipped={false}
                    selected={null}
                    targets={[]}
                    lastMove={null}
                    check={false}
                    busy
                    onSquare={() => {}}
                  />
                </div>
              )}
            </div>
          ))}

          <div className="lesson-next">
            {active > 0 && (
              <button className="secondary" onClick={() => setActive(active - 1)}>
                Previous
              </button>
            )}
            {active < chapters.length - 1 && (
              <button className="primary" onClick={() => setActive(active + 1)}>
                Next lesson
              </button>
            )}
          </div>
        </div>
      </div>
    );
  }

  return (
    <>
      <div className="topbar">
        <span className="title">Learn</span>
      </div>
      <div className="screen">
        <div className="card lesson-intro">
          <span className="lesson-mark">
            <IconLearn size={22} />
          </span>
          <div>
            <b>Chess, explained plainly</b>
            <p>
              Six short chapters with diagrams. Start at the board and work up
              to tactics and endgames.
            </p>
          </div>
        </div>

        {error && <div className="notice bad">{error}</div>}
        {chapters == null && !error && (
          <div className="card empty">Loading lessons…</div>
        )}

        <div className="lesson-list">
          {chapters?.map((chapter, index) => (
            <button
              className="card lesson-card"
              key={chapter.title}
              onClick={() => setActive(index)}
            >
              <span className="lesson-number">{index + 1}</span>
              <span className="lesson-copy">
                <b>{chapter.title}</b>
                <small>{chapter.subtitle}</small>
              </span>
              <span className="lesson-count">{chapter.sections.length}</span>
              <IconChevron size={14} />
            </button>
          ))}
        </div>
      </div>
    </>
  );
}
