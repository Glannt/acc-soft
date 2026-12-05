import { useCallback, useEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";

import {
  errorMessage,
  getStatus,
  isDesktop,
  listDailySummary,
  listImportBatches,
  listInvoices,
} from "./api";
import { AuditTab } from "./components/AuditTab";
import { DataTab } from "./components/DataTab";
import type { DataView } from "./components/DataTab";
import { ImportTab } from "./components/ImportTab";
import { MappingTab } from "./components/MappingTab";
import { Masthead } from "./components/Masthead";
import { WorkflowTab } from "./components/WorkflowTab";
import { formatNumber } from "./lib/format";
import type { AppStatus, DailySummaryRow, ImportBatch, InvoiceRow } from "./types";

const tabs = [
  { id: "daily", label: "Báo cáo cuối ngày", index: "01" },
  { id: "invoices", label: "Chi tiết hóa đơn", index: "02" },
  { id: "data", label: "Sổ đã nhập", index: "03" },
  { id: "audit", label: "Đối soát", index: "04" },
  { id: "mapping", label: "Cấu hình đối soát", index: "05" },
  { id: "workflow", label: "Quy trình", index: "06" },
] as const;

type TabId = (typeof tabs)[number]["id"];

const today = new Intl.DateTimeFormat("vi-VN", {
  day: "2-digit",
  month: "2-digit",
  year: "numeric",
}).format(new Date());

interface TabBarProps {
  active: TabId;
  onChange: (tab: TabId) => void;
}

function TabBar({ active, onChange }: TabBarProps) {
  const refs = useRef<Array<HTMLButtonElement | null>>([]);

  const handleKeyDown = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    let nextIndex = index;

    if (event.key === "ArrowRight") {
      nextIndex = (index + 1) % tabs.length;
    } else if (event.key === "ArrowLeft") {
      nextIndex = (index - 1 + tabs.length) % tabs.length;
    } else if (event.key === "Home") {
      nextIndex = 0;
    } else if (event.key === "End") {
      nextIndex = tabs.length - 1;
    } else {
      return;
    }

    event.preventDefault();
    const next = tabs[nextIndex];
    if (next) {
      onChange(next.id);
      requestAnimationFrame(() => refs.current[nextIndex]?.focus());
    }
  };

  return (
    <div className="tabs" role="tablist" aria-label="Khu vực làm việc">
      {tabs.map((tab, index) => {
        const selected = tab.id === active;
        return (
          <button
            key={tab.id}
            ref={(element) => {
              refs.current[index] = element;
            }}
            type="button"
            role="tab"
            id={`tab-${tab.id}`}
            aria-selected={selected}
            aria-controls={`panel-${tab.id}`}
            tabIndex={selected ? 0 : -1}
            className={`tab${selected ? " is-active" : ""}`}
            onClick={() => onChange(tab.id)}
            onKeyDown={(event) => handleKeyDown(event, index)}
          >
            <span className="tab-index">{tab.index}</span>
            <span>{tab.label}</span>
          </button>
        );
      })}
    </div>
  );
}

export default function App() {
  const [activeTab, setActiveTab] = useState<TabId>("daily");
  const [dataView, setDataView] = useState<DataView>("invoices");
  const [status, setStatus] = useState<AppStatus | null>(null);
  const [dailyRows, setDailyRows] = useState<DailySummaryRow[]>([]);
  const [invoices, setInvoices] = useState<InvoiceRow[]>([]);
  const [batches, setBatches] = useState<ImportBatch[]>([]);
  const [loading, setLoading] = useState(true);
  const [fatal, setFatal] = useState<string | null>(null);
  const [importCount, setImportCount] = useState(0);
  const [auditRequest, setAuditRequest] = useState<{ runId: string; nonce: number } | null>(null);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const [nextStatus, nextDaily, nextInvoices, nextBatches] = await Promise.all([
        getStatus(),
        listDailySummary(),
        listInvoices(),
        listImportBatches(),
      ]);
      setStatus(nextStatus);
      setDailyRows(nextDaily);
      setInvoices(nextInvoices);
      setBatches(nextBatches);
      setFatal(null);
    } catch (cause) {
      setFatal(errorMessage(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const handleImported = useCallback(async () => {
    setImportCount((count) => count + 1);
    await refresh();
  }, [refresh]);

  const openAuditRun = (runId: string) => {
    setAuditRequest((current) => ({ runId, nonce: (current?.nonce ?? 0) + 1 }));
    setActiveTab("audit");
  };

  const openLedger = (view: DataView) => {
    setDataView(view);
    setActiveTab("data");
  };

  return (
    <div className="app-shell">
      <Masthead status={status} />

      <main>
        <section className="hero">
          <div className="hero-copy">
            <p className="eyebrow">Bàn kiểm tra · {today}</p>
            <h1>
              Rà soát hóa đơn,
              <br />
              <em>theo từng dòng nguồn.</em>
            </h1>
            <p className="lede">
              Nhập báo cáo cuối ngày và chi tiết hóa đơn KiotViet vào một sổ cục bộ. Mọi con số
              giữ nguyên đơn vị đồng Việt Nam và dấu vết về dòng gốc.
            </p>
            {!isDesktop && (
              <p className="preview-note">
                Bản xem trước trong trình duyệt dùng dữ liệu mẫu. Bản desktop mới ghi vào SQLite.
              </p>
            )}
          </div>

          <aside className="hero-card" aria-label="Tóm tắt sổ cục bộ">
            <div className="hero-card-head">
              <span>Sổ cục bộ</span>
              <span className="stamp">UTC+7</span>
            </div>
            <dl>
              <div>
                <dt>Hóa đơn</dt>
                <dd>{status ? formatNumber(status.invoices) : "—"}</dd>
              </div>
              <div>
                <dt>Dòng tổng hợp</dt>
                <dd>{status ? formatNumber(status.dailySummaryRows) : "—"}</dd>
              </div>
              <div>
                <dt>Lần nhập</dt>
                <dd>{status ? formatNumber(status.importBatches) : "—"}</dd>
              </div>
            </dl>
            <p className="hero-card-foot">
              <span className={`dot ${status ? "is-live" : ""}`} aria-hidden="true" />
              {fatal ? "Không kết nối được sổ" : status ? "Đã kết nối SQLite" : "Đang mở sổ…"}
            </p>
          </aside>
        </section>

        {fatal && (
          <div className="notice notice-error page-notice" role="alert">
            <span className="notice-kicker">Không mở được sổ dữ liệu</span>
            <span className="notice-body">{fatal}</span>
          </div>
        )}

        <TabBar active={activeTab} onChange={setActiveTab} />

        <div className="tab-panels">
          <div
            id="panel-daily"
            role="tabpanel"
            aria-labelledby="tab-daily"
            tabIndex={0}
            hidden={activeTab !== "daily"}
            className="tab-panel"
          >
            <ImportTab
              kind="daily"
              onImported={handleImported}
              onOpenLedger={() => openLedger("daily")}
            />
          </div>

          <div
            id="panel-invoices"
            role="tabpanel"
            aria-labelledby="tab-invoices"
            tabIndex={0}
            hidden={activeTab !== "invoices"}
            className="tab-panel"
          >
            <ImportTab
              kind="invoices"
              onImported={handleImported}
              onOpenLedger={() => openLedger("invoices")}
            />
          </div>

          <div
            id="panel-data"
            role="tabpanel"
            aria-labelledby="tab-data"
            tabIndex={0}
            hidden={activeTab !== "data"}
            className="tab-panel"
          >
            <DataTab
              status={status}
              dailyRows={dailyRows}
              invoices={invoices}
              batches={batches}
              loading={loading}
              view={dataView}
              onViewChange={setDataView}
            />
          </div>

          <div
            id="panel-audit"
            role="tabpanel"
            aria-labelledby="tab-audit"
            tabIndex={0}
            hidden={activeTab !== "audit"}
            className="tab-panel"
          >
            <AuditTab refreshKey={importCount} openRequest={auditRequest} />
          </div>

          <div
            id="panel-mapping"
            role="tabpanel"
            aria-labelledby="tab-mapping"
            tabIndex={0}
            hidden={activeTab !== "mapping"}
            className="tab-panel"
          >
            {activeTab === "mapping" && <MappingTab />}
          </div>

          <div
            id="panel-workflow"
            role="tabpanel"
            aria-labelledby="tab-workflow"
            tabIndex={0}
            hidden={activeTab !== "workflow"}
            className="tab-panel"
          >
            {activeTab === "workflow" && <WorkflowTab onOpenAuditRun={openAuditRun} />}
          </div>
        </div>
      </main>

      <footer className="app-footer">
        <span>Sổ cục bộ · dữ liệu không rời khỏi máy này</span>
        <span>UTC+7 · VND · hợp đồng giao diện 0.10.0</span>
      </footer>
    </div>
  );
}
