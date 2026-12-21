#!/usr/bin/env bash
# Testleri cihazda çalıştırır: optimizasyonsuz, 2 iş, bellek sınırlı (2026-10-03'te release+LTO test derlemesi cihazı kilitledi).
# Kullanım: scripts/test.sh [ssh-hedefi] [test-süzgeci]
set -euo pipefail
host=${1:-wificorrect}
filter=${2:-}
cd "$(dirname "$0")/.."
# deploy/ altından yalnızca testlerin include_str! ile okuduğu dosyalar: dnsmasq ayarı, PPPoE birimi, güvenlik duvarı ve hız
# kuralları, dhcpcd ve pppd kancaları
tar -cf - Cargo.toml Cargo.lock .cargo src tests deploy/debian/etc/dnsmasq.d deploy/debian/etc/systemd/system/wificorrect-pppoe.service \
  deploy/debian/etc/systemd/system/wificorrect-gece.service \
  deploy/debian/etc/wificorrect/guvenlik.nft deploy/debian/etc/wificorrect/hiz.nft deploy/debian/etc/dhcpcd.exit-hook \
  deploy/debian/etc/ppp/ip-up.d/wificorrect deploy/debian/etc/ppp/ip-down.d/wificorrect | ssh "$host" "set -e; mkdir -p /root/rza; cd /root/rza; rm -rf src tests; tar -xf - -C /root/rza
systemd-run --scope -q -p MemoryMax=1200M nice -n 10 timeout 1500 cargo test -j 2 $filter 2>&1 | grep -E '^(error|warning)|-->|FAILED|test result|panicked' -A4 | head -60"
