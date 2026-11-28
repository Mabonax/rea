use rea_common::{BUS_NAME, Health, INTERFACE, PATH, SystemInfo};

pub struct Client {
    connection: zbus::Connection,
}

impl Client {
    pub async fn connect() -> zbus::Result<Self> {
        Ok(Self {
            connection: zbus::Connection::system().await?,
        })
    }

    async fn proxy(&self) -> zbus::Result<zbus::Proxy<'_>> {
        zbus::Proxy::new(&self.connection, BUS_NAME, PATH, INTERFACE).await
    }

    pub async fn info(&self) -> zbus::Result<SystemInfo> {
        self.proxy().await?.call("GetSystemInfo", &()).await
    }

    pub async fn health(&self) -> zbus::Result<Health> {
        self.proxy().await?.call("GetHealth", &()).await
    }

    pub async fn version(&self) -> zbus::Result<String> {
        self.proxy().await?.call("GetVersion", &()).await
    }

    pub async fn capabilities(&self) -> zbus::Result<Vec<String>> {
        self.proxy().await?.call("ListCapabilities", &()).await
    }

    pub async fn get(&self, key: &str) -> zbus::Result<String> {
        self.proxy().await?.call("GetConfig", &(key,)).await
    }

    pub async fn set(&self, key: &str, value: &str) -> zbus::Result<()> {
        self.proxy().await?.call("SetConfig", &(key, value)).await
    }

    pub async fn applications(&self) -> zbus::Result<Vec<(String, u32, bool)>> {
        self.proxy().await?.call("ListApplications", &()).await
    }

    pub async fn app_status(&self) -> zbus::Result<String> {
        self.proxy().await?.call("GetApplicationStatus", &()).await
    }

    pub async fn set_permission(&self, id: &str, action: &str, allowed: bool) -> zbus::Result<()> {
        self.proxy()
            .await?
            .call("SetApplicationPermission", &(id, action, allowed))
            .await
    }

    pub async fn audit(&self) -> zbus::Result<(bool, String)> {
        self.proxy().await?.call("GetAuditStatus", &()).await
    }
}
