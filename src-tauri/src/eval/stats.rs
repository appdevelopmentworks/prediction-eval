// 集計の統計量(§7.4)。外部クレートに頼らず、標準的なアルゴリズムで実装する。

/// 標本平均。
pub fn mean(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    xs.iter().sum::<f64>() / xs.len() as f64
}

/// 中央値。空なら 0。
pub fn median(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    let mut v = xs.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// 標本標準偏差(不偏, ddof=1)。要素 2 未満は `None`。
pub fn sample_sd(xs: &[f64]) -> Option<f64> {
    let n = xs.len();
    if n < 2 {
        return None;
    }
    let m = mean(xs);
    let var = xs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1) as f64;
    Some(var.sqrt())
}

/// 1 標本 t 統計量 `mean / (sd/sqrt(n))`。要素 2 未満や sd=0 は `None`。
pub fn t_statistic(xs: &[f64]) -> Option<f64> {
    let n = xs.len();
    if n < 2 {
        return None;
    }
    let sd = sample_sd(xs)?;
    if sd == 0.0 {
        return None;
    }
    Some(mean(xs) / (sd / (n as f64).sqrt()))
}

/// 片側二項検定の p 値 `P(X >= k | n, p=0.5)`(§7.4)。
/// pmf を漸化式で積み上げて下側 `P(X<k)` を求め、補集合で返す。
pub fn binomial_sf_inclusive(k: usize, n: usize) -> f64 {
    if k == 0 {
        return 1.0;
    }
    if k > n {
        return 0.0;
    }
    let p = 0.5_f64;
    // pmf(0) = (1-p)^n
    let mut pmf = (1.0 - p).powi(n as i32);
    let mut cdf_below = 0.0; // sum_{i=0}^{k-1}
    for i in 0..k {
        cdf_below += pmf;
        // pmf(i+1) = pmf(i) * (n-i)/(i+1) * p/(1-p)
        pmf = pmf * ((n - i) as f64) / ((i + 1) as f64) * (p / (1.0 - p));
    }
    (1.0 - cdf_below).clamp(0.0, 1.0)
}

/// 両側 t 検定の p 値(自由度 df)。`p = I_x(df/2, 1/2)`, `x = df/(df+t^2)`。
pub fn t_test_two_sided_p(t: f64, df: f64) -> f64 {
    if df <= 0.0 {
        return f64::NAN;
    }
    let x = df / (df + t * t);
    betai(df / 2.0, 0.5, x)
}

// ---- 数値計算: 対数ガンマ・正則化不完全ベータ(Numerical Recipes 由来) -------

fn gammln(xx: f64) -> f64 {
    const COF: [f64; 6] = [
        76.18009172947146,
        -86.50532032941677,
        24.01409824083091,
        -1.231739572450155,
        0.1208650973866179e-2,
        -0.5395239384953e-5,
    ];
    let x = xx;
    let mut y = xx;
    let mut tmp = x + 5.5;
    tmp -= (x + 0.5) * tmp.ln();
    let mut ser = 1.000000000190015;
    for c in COF.iter() {
        y += 1.0;
        ser += c / y;
    }
    -tmp + (2.5066282746310005 * ser / x).ln()
}

/// 正則化不完全ベータ関数 I_x(a, b)。
fn betai(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let bt = (gammln(a + b) - gammln(a) - gammln(b) + a * x.ln() + b * (1.0 - x).ln()).exp();
    if x < (a + 1.0) / (a + b + 2.0) {
        bt * betacf(a, b, x) / a
    } else {
        1.0 - bt * betacf(b, a, 1.0 - x) / b
    }
}

fn betacf(a: f64, b: f64, x: f64) -> f64 {
    const MAXIT: usize = 200;
    const EPS: f64 = 3.0e-12;
    const FPMIN: f64 = 1.0e-300;

    let qab = a + b;
    let qap = a + 1.0;
    let qam = a - 1.0;
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < FPMIN {
        d = FPMIN;
    }
    d = 1.0 / d;
    let mut h = d;

    for m in 1..=MAXIT {
        let m = m as f64;
        let m2 = 2.0 * m;
        let aa = m * (b - m) * x / ((qam + m2) * (a + m2));
        d = 1.0 + aa * d;
        if d.abs() < FPMIN {
            d = FPMIN;
        }
        c = 1.0 + aa / c;
        if c.abs() < FPMIN {
            c = FPMIN;
        }
        d = 1.0 / d;
        h *= d * c;
        let aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
        d = 1.0 + aa * d;
        if d.abs() < FPMIN {
            d = FPMIN;
        }
        c = 1.0 + aa / c;
        if c.abs() < FPMIN {
            c = FPMIN;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < EPS {
            break;
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() < tol
    }

    #[test]
    fn binomial_known_values() {
        // P(X>=8 | n=10) = (45+10+1)/1024 = 56/1024
        assert!(approx(binomial_sf_inclusive(8, 10), 56.0 / 1024.0, 1e-12));
        // P(X>=10 | n=10) = 1/1024
        assert!(approx(binomial_sf_inclusive(10, 10), 1.0 / 1024.0, 1e-12));
        // 全域
        assert!(approx(binomial_sf_inclusive(0, 10), 1.0, 1e-12));
        // P(X>=5 | n=10) = (252+210+120+45+10+1)/1024 = 638/1024
        assert!(approx(binomial_sf_inclusive(5, 10), 638.0 / 1024.0, 1e-12));
    }

    #[test]
    fn mean_sd_median() {
        let xs = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert!(approx(mean(&xs), 3.0, 1e-12));
        assert!(approx(median(&xs), 3.0, 1e-12));
        // 不偏分散 = 10/4 = 2.5 → sd = sqrt(2.5)
        assert!(approx(sample_sd(&xs).unwrap(), 2.5_f64.sqrt(), 1e-12));
        assert!(approx(median(&[1.0, 2.0, 3.0, 4.0]), 2.5, 1e-12));
    }

    #[test]
    fn t_statistic_known() {
        // [1..5]: mean=3, sd=sqrt(2.5)=1.5811, t = 3/(1.5811/sqrt5) = 4.24264
        let t = t_statistic(&[1.0, 2.0, 3.0, 4.0, 5.0]).unwrap();
        assert!(approx(t, 4.242640687, 1e-6), "t={t}");
    }

    #[test]
    fn t_pvalue_known() {
        // t=4.242640687, df=4 → 両側 p ≈ 0.013226(R: 2*pt(-4.2426,4))
        let p = t_test_two_sided_p(4.242640687, 4.0);
        assert!(approx(p, 0.013226, 1e-4), "p={p}");
        // t=0 → p=1
        assert!(approx(t_test_two_sided_p(0.0, 10.0), 1.0, 1e-9));
        // df=10, t=2.228 → p ≈ 0.05(t 分布の臨界値)
        assert!(approx(t_test_two_sided_p(2.228, 10.0), 0.05, 2e-3), "p={}", t_test_two_sided_p(2.228, 10.0));
    }
}
