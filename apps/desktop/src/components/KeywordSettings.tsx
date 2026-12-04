import { useEffect, useState } from "react";

import { errorMessage, getSaleKeywords, saveSaleKeywords } from "../api";
import { parseKeywords } from "../lib/audit";
import { formatDateTime } from "../lib/format";
import type { KeywordSet } from "../types";

/**
 * AC-DG-001: the SALE keywords DG06 looks for. Every save is a new version;
 * restoring an old list saves it again, so past runs keep the version they
 * used (spec §10.2). Validation happens in the Rust core.
 */
export function KeywordSettings() {
  const [set, setSet] = useState<KeywordSet | null>(null);
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState("");
  const [note, setNote] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    getSaleKeywords()
      .then(setSet)
      .catch((cause) => setError(errorMessage(cause)));
  }, []);

  const startEdit = (keywords: string[], restoreNote = "") => {
    setText(keywords.join("\n"));
    setNote(restoreNote);
    setError(null);
    setEditing(true);
  };

  const save = async () => {
    setSaving(true);
    try {
      setSet(await saveSaleKeywords(parseKeywords(text), note.trim() || null));
      setEditing(false);
      setError(null);
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  };

  if (!set) {
    return error ? <p className="notice notice-error">{error}</p> : null;
  }

  return (
    <details className="keyword-settings panel">
      <summary>
        <span className="aside-label">Từ khóa SALE · phiên bản {set.active.version}</span>
        <span className="keyword-chips">
          {set.active.keywords.map((keyword) => (
            <code key={keyword}>{keyword}</code>
          ))}
        </span>
      </summary>

      <p className="finding-sub">
        DG06 coi một dòng hàng là sản phẩm SALE khi tên chứa một trong các từ này như một từ riêng,
        không phân biệt hoa/thường (ví dụ “SALE” không khớp “SALEM”). Lần đối soát mới dùng phiên bản
        mới nhất; kết quả cũ giữ phiên bản đã dùng.
      </p>

      {editing ? (
        <div className="review-form">
          <label>
            <span className="aside-label">Mỗi dòng một từ khóa</span>
            <textarea rows={4} value={text} onChange={(event) => setText(event.target.value)} />
          </label>
          <label>
            <span className="aside-label">Ghi chú thay đổi</span>
            <input value={note} onChange={(event) => setNote(event.target.value)} />
          </label>
          <div className="import-actions">
            <button type="button" className="button button-primary" onClick={save} disabled={saving}>
              {saving ? "Đang lưu…" : "Lưu phiên bản mới"}
            </button>
            <button type="button" className="button button-secondary" onClick={() => setEditing(false)}>
              Hủy
            </button>
          </div>
        </div>
      ) : (
        <button type="button" className="button button-secondary" onClick={() => startEdit(set.active.keywords)}>
          Sửa từ khóa
        </button>
      )}

      {error && (
        <div className="notice notice-error" role="alert">
          <span className="notice-body">{error}</span>
        </div>
      )}

      <ol className="review-history">
        {set.history.map((version) => (
          <li key={version.version}>
            <span className="review-when">
              v{version.version} · {formatDateTime(version.createdAt)}
            </span>
            <span>{version.keywords.join(", ")}</span>
            {version.note && <span className="review-note">{version.note}</span>}
            {version.version !== set.active.version && (
              <button
                type="button"
                className="link-button"
                onClick={() => startEdit(version.keywords, `Khôi phục phiên bản ${version.version}`)}
              >
                Khôi phục
              </button>
            )}
          </li>
        ))}
      </ol>
    </details>
  );
}
