# 帝雉（dizhi）

<p align="center">
  <img src="assets/dizhi-logo.png" alt="帝雉 dizhi Logo" width="220" />
</p>

<p align="center">
  <img src="assets/dizhi-hero.png" alt="帝雉 dizhi — PostgreSQL 19 精確商業分攤、台灣營業稅、累進階梯費率、等額本息攤還與中文大寫金額擴充套件" width="760" />
</p>

**台灣野生動物 × PostgreSQL 擴充家族第 10 號成員**

**PostgreSQL 19 精確商業分攤、台灣 5% 營業稅、累進階梯費率、等額本息攤還、NPV／CAGR 與台灣中文大寫金額擴充套件（Rust / `pgrx`，零浮點誤差 `BigUint` + `BigDec`）**

> 沒有安裝原生 Rust 擴充權限、或使用雲端託管 PostgreSQL（Amazon RDS / Aurora / Supabase / AlloyDB / Cloud SQL，PG 14–19）？請使用 100% 語意對齊、免編譯器的純 SQL / PL/pgSQL 可攜版：**[dizhi_portable](https://github.com/bunko666-cloud/dizhi_portable)**（支援 plain SQL、`CREATE EXTENSION` 與 `pg_tle`）。

## 設計哲學

`dizhi`（帝雉，*Syrmaticus mikado*，台灣千元鈔背面守護神鳥）延續台灣野生動物 PostgreSQL 擴充家族的核心理念：**以函數式純函式（`IMMUTABLE STRICT PARALLEL SAFE`）讓帳務分攤、營業稅拆算、階梯手續費與期數攤還直接在 PostgreSQL 記憶體中貼近資料執行**，不需將大量交易明細序列化搬運至應用層算完再寫回，也不讓 IEEE-754 `float8` 漂移滲入總帳與對帳流程。

- **全部 19 支公開函式皆為 `IMMUTABLE STRICT PARALLEL SAFE`**：可直接用於 `GENERATED ALWAYS AS (...) STORED` 生成欄位、運算式索引（Expression Index）與平行查詢（Parallel Query）。
- **零浮點誤差核心（`BigUint` + `BigDec`）**：內建無外部依賴的任意精度十進位核心（base 2³² `BigUint` 與 `BigDec`），保證商業分攤總和恆等於原始金額（一分不差）、銀行家四捨六入五成雙與台灣稅法四捨五入精確無誤。
- **台灣商業與稅務在地語意**：內建台灣營業稅 5% 內含／外加雙向拆算（`gross = net + tax` 恆成立）、國稅局元位四捨五入，以及台灣法定支票／發票中文大寫金額（`壹貳參肆伍陸柒捌玖拾佰仟萬億兆` 與精確補零規則）。
- **明確的錯誤契約**：不合法輸入（空陣列、負權重、總權重為零、負本金、超出範圍的 `scale`、`NaN`／`Infinity` 等）統一拋出標準 `SQLSTATE 22023`（`invalid_parameter_value`）。

## 功能總覽（19 支 `IMMUTABLE STRICT PARALLEL SAFE` 函式）

### Group A：精確商業分攤與捨入（4 支）

| # | 函式簽章 | 說明與範例 |
|---:|---|---|
| 1 | `dizhi_allocate_exact(total numeric, weights numeric[], scale integer DEFAULT 0) -> numeric[]` | 最大餘數法（Hamilton / Largest Remainder）精確加權分攤，加總恆等於 `total`：`dizhi_allocate_exact(1000, ARRAY[1,2,3], 0)` → `{167,333,500}` |
| 2 | `dizhi_allocate_equal(total numeric, parts integer, scale integer DEFAULT 0) -> numeric[]` | 精確均分並將餘數依序配入前項：`dizhi_allocate_equal(100, 3, 2)` → `{33.34,33.33,33.33}` |
| 3 | `dizhi_round_half_even(val numeric, scale integer DEFAULT 0) -> numeric` | 銀行家捨入（Round Half to Even）：`2.5` → `2`、`3.5` → `4`、`-2.5` → `-2` |
| 4 | `dizhi_round_tw_tax(val numeric) -> bigint` | 台灣稅法元位四捨五入（Half Away from Zero）：`2.5` → `3`、`-2.5` → `-3` |

### Group B：台灣營業稅與累進階梯費率（4 支）

| # | 函式簽章 | 說明與範例 |
|---:|---|---|
| 5 | `dizhi_tw_vat_split(gross_amount numeric, tax_rate numeric DEFAULT 0.05) -> jsonb` | 含稅價拆算未稅與稅額：`dizhi_tw_vat_split(1050)` → `{"net": 1000, "tax": 50, "rate": 0.05, "gross": 1050}` |
| 6 | `dizhi_tw_vat_add(net_amount numeric, tax_rate numeric DEFAULT 0.05) -> jsonb` | 未稅價外加營業稅：`dizhi_tw_vat_add(100)` → `{"net": 100, "tax": 5, "rate": 0.05, "gross": 105}` |
| 7 | `dizhi_tiered_fee(amount numeric, brackets numeric[], rates numeric[]) -> numeric` | 累進級距手續費／佣金／稅額（6 位小數）：`dizhi_tiered_fee(3000, ARRAY[1000,5000], ARRAY[0.01,0.02,0.03])` → `50.000000` |
| 8 | `dizhi_effective_rate(amount numeric, brackets numeric[], rates numeric[]) -> numeric` | 累進級距實質有效費率（`fee / amount`，6 位小數） |

### Group C：分期攤還與投資現值報酬（5 支）

| # | 函式簽章 | 說明與範例 |
|---:|---|---|
| 9 | `dizhi_pmt(principal numeric, annual_rate numeric, periods integer, scale integer DEFAULT 0) -> numeric` | 等額本息每期應繳金額（月利率 = 年利率 / 12）：`dizhi_pmt(1000000, 0.024, 12, 0)` → `84421` |
| 10 | `dizhi_amortize_summary(principal numeric, annual_rate numeric, periods integer, scale integer DEFAULT 0) -> jsonb` | 完整期數總覽（`pmt`、`periods`、`last_payment`、`total_payment`、`total_interest`），末期自動尾差調平 |
| 11 | `dizhi_amortize_period(principal numeric, annual_rate numeric, periods integer, target_period integer, scale integer DEFAULT 0) -> jsonb` | 查詢指定期數明細（`period`、`payment`、`principal`、`interest`、`remaining_balance`），末期餘額精確歸零 |
| 12 | `dizhi_npv(rate numeric, cashflows numeric[]) -> numeric` | 淨現值 NPV（t = 0 起算，6 位小數）：`dizhi_npv(0.10, ARRAY[-1000, 500, 600, 300])` → `175.807663` |
| 13 | `dizhi_cagr(begin_val numeric, end_val numeric, years numeric) -> numeric` | 年化複合成長率 CAGR（支援小數年，6 位小數）：`dizhi_cagr(100, 121, 2)` → `0.100000` |

### Group D：台灣中文大寫金額、對帳與按日計費（3 支）

| # | 函式簽章 | 說明與範例 |
|---:|---|---|
| 14 | `dizhi_tw_amount_upper(amount bigint) -> text` | 台灣法定中文大寫金額（支援至千兆與負數）：`dizhi_tw_amount_upper(1234500)` → `'壹佰貳拾參萬肆仟伍佰元整'` |
| 15 | `dizhi_reconcile_diff(expected numeric, actual numeric, tolerance numeric DEFAULT 0) -> jsonb` | 帳務對帳差異分析（`status` 為 `MATCH`／`OVER`／`SHORT`、`diff`、`abs_diff`、`within_tolerance`） |
| 16 | `dizhi_prorate_days(amount numeric, used_days integer, total_days integer, scale integer DEFAULT 0) -> numeric` | 訂閱／租約按日比例計費：`dizhi_prorate_days(1000, 10, 30, 2)` → `333.33` |

### 0.2.0 新增：IRR、XIRR、MIRR（3 支）

| # | 函式簽章 | 說明與範例 |
| :---: | :--- | :--- |
| 17 | `dizhi_irr(cashflows numeric[], guess numeric DEFAULT 0.1) -> numeric` | 等距期數內部報酬率，`cashflows[0]` 為第 0 期。`dizhi_irr(ARRAY[-100, 39, 59, 55, 20])` → `0.28094842` |
| 18 | `dizhi_xirr(cashflows numeric[], dates date[], guess numeric DEFAULT 0.1) -> numeric` | 不規則日期內部報酬率，以最早日期為基準、實際天數 / 365。`dizhi_xirr(ARRAY[-10000, 2750, 4250, 3250, 2750], ARRAY['2008-01-01','2008-03-01','2008-10-30','2009-02-15','2009-04-01'])` → `0.37336253` |
| 19 | `dizhi_mirr(cashflows numeric[], finance_rate numeric, reinvest_rate numeric) -> numeric` | 修正內部報酬率：負現金流以融資利率折回第 0 期，正現金流以再投資利率滾到最後一期。`dizhi_mirr(ARRAY[-120000, 39000, 30000, 21000, 37000, 46000], 0.10, 0.12)` → `0.12609413` |

三支新函式同樣是 `IMMUTABLE STRICT PARALLEL SAFE`。現金流必須同時含正值與負值，長度不一致或利率不大於 -1 時回傳 SQLSTATE `22023`。結果四捨五入到小數 8 位。求解先用牛頓法，不收斂時改用二分法。


## PostgreSQL 19.0 實測範例

```sql
CREATE EXTENSION dizhi;

-- 1. 精確加權分攤（總和永遠等於 1000，一分不差）
SELECT dizhi_allocate_exact(1000, ARRAY[1, 2, 3], 0);
--  {167,333,500}

-- 2. 台灣 5% 營業稅含稅拆算
SELECT dizhi_tw_vat_split(1050);
--  {"net": 1000, "tax": 50, "rate": 0.05, "gross": 1050}

-- 3. 100 萬年利率 2.4% 分 12 期攤還總覽（末期自動尾差調平）
SELECT dizhi_amortize_summary(1000000, 0.024, 12, 0);
--  {"pmt": 84421, "periods": 12, "last_payment": 84415, "total_payment": 1013046, "total_interest": 13046}

-- 4. 台灣支票／發票中文大寫金額
SELECT dizhi_tw_amount_upper(1234500);
--  壹佰貳拾參萬肆仟伍佰元整

-- 5. 直接用於 Generated Column 與 Expression Index
CREATE TABLE invoices (
  id serial PRIMARY KEY,
  gross_amount bigint NOT NULL,
  vat_tax bigint GENERATED ALWAYS AS ((dizhi_tw_vat_split(gross_amount)->>'tax')::bigint) STORED,
  upper_text text GENERATED ALWAYS AS (dizhi_tw_amount_upper(gross_amount)) STORED
);
CREATE INDEX idx_invoices_upper ON invoices (dizhi_tw_amount_upper(gross_amount));
CREATE INDEX idx_invoices_vat_net ON invoices (((dizhi_tw_vat_split(gross_amount)->>'net')::bigint));
```

## 編譯與安裝（PostgreSQL 19）

```bash
# 需安裝 Rust 工具鏈、cargo-pgrx (=0.19.5) 與 postgresql-server-dev-19
cd rust
cargo test --lib
cargo pgrx package --pg-config /usr/lib/postgresql/19/bin/pg_config
```

安裝 `.so`、`dizhi.control` 與 `sql/dizhi--0.1.0.sql` 後，於資料庫執行：

```sql
CREATE EXTENSION dizhi;
```

## 驗證紀錄

- Rust 單元測試（`cargo test --manifest-path rust/Cargo.toml --lib`）：**17 / 17 passed**
- PostgreSQL 19.0 整合驗證（`tests/verify.sql`）：**171 / 171 checks passed, 0 failed**（見 `results/pg19_verify.log` 與 `results/catalog.txt`）
- 與可攜版 `dizhi_portable 0.1.0` 在 PostgreSQL 19.0 + `pg_tle 1.5.3` 三路對照：**1,894 / 1,894 向量（5,682 次比對）100% `::text` 位元一致、0 差異**

## 授權

Apache License 2.0（見 [LICENSE](LICENSE)）。
