# セットアップと起動

Apple Container（`container` CLI）で、release の image を動かします。host（machine-metrics-view を動かす環境）の `127.0.0.1` だけに出し、LAN にもインターネットにも開きません。

| 物 | 値 |
|---|---|
| image | `ghcr.io/uraitakahito/machine-metrics-view:latest`（いちばん新しいバージョン。バージョンごとの名 `ghcr.io/uraitakahito/machine-metrics-view:v<version>` も在り、release に digest があります。arm64） |
| container | `machine-metrics-view`（`127.0.0.1:8824` → 中の 8824。メモリは Apple Container の下限の 200 MiB、CPU は 1） |
| URL | host のブラウザから `http://127.0.0.1:8824/`（画面） |
| data | 無い（DB も volume も持たない。鍵も token も持たない） |
| 記録 | `container logs machine-metrics-view`（起動した時の行・止める合図・断った要求の行） |

## 設定

設定は環境変数 2 つです。起動する時に 1 度読み、形が違えば、訳を出して起動しません。空の値は、書かないのと同じです。

| 名 | 中身 | 既定 |
|---|---|---|
| `MACHINE_METRICS_VIEW_LISTEN` | 待ち受ける所。port を `0` にすると、空いた port を OS が選び、起動した時の記録の行に出る | `127.0.0.1:8824`（image の中では `0.0.0.0:8824`。image の既定のままでよい） |
| `MACHINE_METRICS_VIEW_PROMETHEUS_URL` | 値を読む、machine-metrics の Prometheus の HTTP API の聞く先。`http://<host>:<port>` の形（host は英数字と `.`・`-`、port は 1〜65535。後ろの `/` 1 つは受ける。パス・`https://`・利用者の名は受けない）。画面の値（[API リファレンス](api.md)）を読むたびに、`GET /api/v1/query`・`GET /api/v1/query_range` で決めた問いを聞く（読むだけ。答えは 15 秒控える） | 無い（どの値も読まず、「設定されていません」の訳を返す） |

- container の中の `127.0.0.1` は container 自身で、host の port には届きません。container で動かす時は、Prometheus の container の名で `MACHINE_METRICS_VIEW_PROMETHEUS_URL=http://machine-metrics.box:9090`（container の中の Prometheus の口）と書きます（既定の network では、Apple Container の DNS が domain `box` の名を答えます。domain の付かない名では届きません）。
- container の外（手元で試す時）から Prometheus を読むなら、host に出した口 `MACHINE_METRICS_VIEW_PROMETHEUS_URL=http://127.0.0.1:8810` です。

## 起動する

初めて作る時の 2 行です。もう `machine-metrics-view` の container が在る時は打ちません（名と口がぶつかって止まります）。止まっているだけなら下の「停止と再起動」の `container start`、バージョンを替えるなら「アップデート」です。`container system start` の後に打ちます。

```sh
container image pull ghcr.io/uraitakahito/machine-metrics-view:latest
container run -d --name machine-metrics-view -p 127.0.0.1:8824:8824 -m 200M -c 1 -e MACHINE_METRICS_VIEW_PROMETHEUS_URL=http://machine-metrics.box:9090 ghcr.io/uraitakahito/machine-metrics-view:latest
```

`latest` は、いちばん新しいバージョン（rc でない）を指す名で、バージョンを出すたびに、release の workflow が終わった時に替わります。バージョンを決めて起動するなら、`latest` を `v<version>`（例 `v0.1.0`）に替えて打ちます。起動したバージョンは「動作確認」の 2 の `version` で見ます。

- Prometheus より先に起動してもかまいません（起動する時には聞きません）。

> [!WARNING]
> `-p` には必ず `127.0.0.1:` を書きます。`-p 8824:8824` と書くと LAN に開きます。

## 停止と再起動

```sh
container stop machine-metrics-view
container start machine-metrics-view
```

- host を再起動すると、container は止まったままになります。`container system start` の後に `container start machine-metrics-view` を打ち、「動作確認」をします。

<!-- 前の見出し「版を上げる」への link（出した release の本文に在る）の着く所。消さない。 -->
<div id="版を上げる"></div>

## アップデート

新しいバージョンは、GitHub の [release](https://github.com/uraitakahito/machine-metrics-view/releases) に出ます。data を持たないので、写しも移行も要りません。止めてから起動するまでの間は、画面が開けません。

1. 今のバージョンを見る: `curl -fsS http://127.0.0.1:8824/healthz` の `version`。
2. [CHANGELOG.md](https://github.com/uraitakahito/machine-metrics-view/blob/main/CHANGELOG.md) の、今のバージョンより後から上げるバージョンまでの節を読みます。各節の「動かし方」の行に、そのバージョンに上げる時に替える物（image・設定・container の名・口）を書いてあります。替える物があれば、5 の命令をそれに合わせます。
3. image を取り、digest を見ます:

   ```sh
   container image pull ghcr.io/uraitakahito/machine-metrics-view:latest
   container image inspect ghcr.io/uraitakahito/machine-metrics-view:latest | grep -o '"digest" *: *"sha256:[0-9a-f]*"'   # release の digest がこの中にあるか
   ```

   上げるバージョンを決めて取るなら、`latest` を `v<version>` に替えます（5 も同じ字にします）。release の digest は、`container image inspect` の `variants` の中の `digest` に出ます（`container image list` に出る digest は、Apple Container が付ける別の値です）。無ければ、その image は使いません。
4. 止めて消します:

   ```sh
   container stop machine-metrics-view
   container delete machine-metrics-view
   ```

5. 新しいバージョンで、「起動する」の `container run` を打ちます（3 で `v<version>` を取ったなら、末尾の `latest` も同じ字に替えます）。
6. 「動作確認」の 1〜4 をします。2 の `version` が上げたバージョンなら、上がっています。
7. 開いたままのブラウザの画面を読み込み直します。

## 前のバージョンに戻す

前のバージョンで、「アップデート」の 3〜7 をします（data を持たないので、戻す物はありません）。3 と 5 の `latest` は戻す先のバージョン `v<version>` に替えます（`latest` はいちばん新しいバージョンを指すので、前のバージョンになりません）。

## 動作確認

1. `container list` で `machine-metrics-view` が `running`。
2. `curl -fsS http://127.0.0.1:8824/healthz` が `{"now":"…","status":"ok","version":"<version>","web":"built"}` の中身を返す（`version` が起動したバージョン。**`web` が `built`**: 埋め込んだ画面が build した物。`placeholder` なら、画面の入っていない image）。これは machine-metrics-view 自身が生きているかで、Prometheus には聞きません。
3. `lsof -nP -iTCP:8824 -sTCP:LISTEN` が `127.0.0.1:8824` だけを出す（`*:` で始まる行があれば LAN に開いている）。
4. ブラウザで `http://127.0.0.1:8824/` を開き、上の帯に「machine-metrics-view」とバージョンが出る。出ない時は、`container logs machine-metrics-view` を読みます。頭の行は `machine-metrics-view <version> listen=0.0.0.0:8824 prometheus=http://machine-metrics.box:9090` です（Prometheus の設定が無ければ `prometheus=-`）。

## 決まり

- **出すのは host の `127.0.0.1` だけ**: `-p` には必ず `127.0.0.1:` を書きます（上の「起動する」の注意）。container の中では `0.0.0.0:8824` で待ち受けますが、外へ出すのは host の `127.0.0.1:8824` だけです。
- **公開する写しは、作り物のデータから**: 本・README・PR に載せる画面の写しは、動かしている Prometheus でなく、ブラウザの試験の偽の Prometheus（`e2e/stub.mjs`）に向けた画面から撮ります（host の process や container の名が出るため）。偽の相手は `cd e2e && STUB_LISTEN=127.0.0.1:18911 node stub.mjs` で起動し、下の「手元で試す」の命令に `MACHINE_METRICS_VIEW_PROMETHEUS_URL=http://127.0.0.1:18911` を足して向けます。

## 手元で試す

手元で試す時は、動かしているサービスの port（`8824`）と重ならない port で起動します。下の例は `18910` です。

```sh
ci/build-web.sh   # 画面を WebAssembly にして、サーバーが埋め込む置き場（crates/server/web/）に置く
MACHINE_METRICS_VIEW_LISTEN=127.0.0.1:18910 cargo run --bin machine-metrics-view-server
```

ブラウザで `http://127.0.0.1:18910/` を開くと、画面が出ます。止めるのは Ctrl-C です。

`ci/build-web.sh` を流さずに起動すると、画面の代わりの物が埋め込まれ、ブラウザには「画面を起動できません」の字が出ます。`/healthz` の `web` の欄で、どちらかが分かります（`built` か `placeholder`）。

```sh
curl -s http://127.0.0.1:18910/healthz
# {"now":"…","status":"ok","version":"0.1.3","web":"built"}
```

起動した時の記録の行には、バージョン・待ち受ける所・聞く先が出ます。

```text
machine-metrics-view 0.1.3 listen=127.0.0.1:18910 prometheus=-
```
