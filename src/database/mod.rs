use cdrs_tokio::cluster::session::{Session, SessionBuilder, TcpSessionBuilder};
use cdrs_tokio::cluster::{NodeTcpConfigBuilder, TcpConnectionManager};
use cdrs_tokio::load_balancing::RoundRobinLoadBalancingStrategy;
use cdrs_tokio::transport::TransportTcp;
use std::sync::Arc;

pub async fn connect() -> anyhow::Result<
    Arc<
        Session<
            TransportTcp,
            TcpConnectionManager,
            RoundRobinLoadBalancingStrategy<TransportTcp, TcpConnectionManager>,
        >,
    >,
> {
    let cluster_config = NodeTcpConfigBuilder::new()
        .with_contact_point("127.0.0.1:9042".into())
        .build()
        .await?;

    let lb_strategy = RoundRobinLoadBalancingStrategy::<TransportTcp, TcpConnectionManager>::new();

    let session = TcpSessionBuilder::new(lb_strategy, cluster_config)
        .build()
        .await?;

    Ok(Arc::new(session))
}
