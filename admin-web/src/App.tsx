import { useCallback, useEffect, useState } from "react";
import { clearStoredToken, getStoredToken } from "./api/client";
import { fetchAdminProfile, type AdminProfile } from "./api/profile";
import { Layout } from "./components/Layout";
import { AdminAddPage } from "./pages/AdminAddPage";
import { AdminListPage } from "./pages/AdminListPage";
import { AdminLoginPage } from "./pages/AdminLoginPage";
import { AdminProfileEditPage } from "./pages/AdminProfileEditPage";
import { AdminProfilePage } from "./pages/AdminProfilePage";
import { FacilitiesPage } from "./pages/FacilitiesPage";
import { LogsPage } from "./pages/LogsPage";
import { PermissionRequestsPage } from "./pages/PermissionRequestsPage";
import { SuspendedUsersPage } from "./pages/SuspendedUsersPage";
import { AdminEventCalendarPage } from "./pages/AdminEventCalendarPage";
import { AdminEventsPage } from "./pages/AdminEventsPage";
import { AdminSearchPage } from "./pages/AdminSearchPage";
import { AdminTimelinePage } from "./pages/AdminTimelinePage";
import { ReportDetailPage } from "./pages/ReportDetailPage";
import { ReportsPage } from "./pages/ReportsPage";
import { parseHashRoute, parseReportIdFromHash, ROUTE_HASH, type AdminRoute } from "./routes";

export function App() {
  const [authenticated, setAuthenticated] = useState<boolean>(() => Boolean(getStoredToken()));
  const [profile, setProfile] = useState<AdminProfile | null>(null);
  const [route, setRoute] = useState<AdminRoute>(() => parseHashRoute(window.location.hash));
  const [selectedReportId, setSelectedReportId] = useState<number | null>(() =>
    parseReportIdFromHash(window.location.hash),
  );
  const [adminListFlash, setAdminListFlash] = useState<string | null>(null);

  const navigate = useCallback((next: AdminRoute) => {
    setRoute(next);
    if (next !== "report-detail") {
      setSelectedReportId(null);
    }
    const targetHash = ROUTE_HASH[next];
    if (window.location.hash !== targetHash) {
      window.location.hash = targetHash;
    }
  }, []);

  const navigateToReportDetail = useCallback((reportId: number) => {
    setSelectedReportId(reportId);
    setRoute("report-detail");
    const targetHash = `#/reports/${reportId}`;
    if (window.location.hash !== targetHash) {
      window.location.hash = targetHash;
    }
  }, []);

  const handleUnauthorized = useCallback(() => {
    clearStoredToken();
    setProfile(null);
    setAuthenticated(false);
  }, []);

  useEffect(() => {
    const onHashChange = () => {
      setRoute(parseHashRoute(window.location.hash));
      setSelectedReportId(parseReportIdFromHash(window.location.hash));
    };
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }, []);

  useEffect(() => {
    if (!authenticated) return;
    let active = true;
    fetchAdminProfile().then(
      (data) => {
        if (!active) return;
        setProfile(data);
      },
      () => {
        if (!active) return;
        handleUnauthorized();
      },
    );
    return () => {
      active = false;
    };
  }, [authenticated, handleUnauthorized]);

  if (!authenticated) {
    return (
      <AdminLoginPage
        onLoginSuccess={() => {
          setProfile(null);
          setAuthenticated(true);
          navigate("reports");
        }}
      />
    );
  }

  if (!profile) {
    return (
      <main className="login-container">
        <p>セッションを確認しています...</p>
      </main>
    );
  }

  return (
    <Layout currentRoute={route} profile={profile} onNavigate={navigate}>
      {route === "logs" && <LogsPage onUnauthorized={handleUnauthorized} />}
      {route === "admins" && (
        <AdminListPage
          flashMessage={adminListFlash}
          onNavigateAdd={() => {
            setAdminListFlash(null);
            navigate("admins-new");
          }}
          onUnauthorized={handleUnauthorized}
        />
      )}
      {route === "admins-new" && (
        <AdminAddPage
          onSuccess={(message) => {
            setAdminListFlash(message);
            navigate("admins");
          }}
          onCancel={() => navigate("admins")}
          onUnauthorized={handleUnauthorized}
        />
      )}
      {route === "suspended-users" && <SuspendedUsersPage onUnauthorized={handleUnauthorized} />}
      {route === "permission-requests" && (
        <PermissionRequestsPage onUnauthorized={handleUnauthorized} />
      )}
      {route === "facilities" && <FacilitiesPage onUnauthorized={handleUnauthorized} />}
      {route === "profile" && (
        <AdminProfilePage
          onNavigateEdit={() => navigate("profile-edit")}
          onLoggedOut={handleUnauthorized}
          onProfileLoaded={setProfile}
        />
      )}
      {route === "profile-edit" && (
        <AdminProfileEditPage
          onSaved={(updated) => {
            setProfile(updated);
            navigate("profile");
          }}
          onCancel={() => navigate("profile")}
          onUnauthorized={handleUnauthorized}
        />
      )}
      {route === "reports" && (
        <ReportsPage onSelectReport={navigateToReportDetail} onUnauthorized={handleUnauthorized} />
      )}
      {route === "report-detail" && selectedReportId != null && (
        <ReportDetailPage
          reportId={selectedReportId}
          onBack={() => navigate("reports")}
          onUnauthorized={handleUnauthorized}
        />
      )}
      {route === "search" && <AdminSearchPage onUnauthorized={handleUnauthorized} />}
      {route === "timeline" && <AdminTimelinePage onUnauthorized={handleUnauthorized} />}
      {route === "events" && <AdminEventsPage onUnauthorized={handleUnauthorized} />}
      {route === "event-calendar" && <AdminEventCalendarPage onUnauthorized={handleUnauthorized} />}
    </Layout>
  );
}
