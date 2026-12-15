/-
Evidence fusion for CMD 0014.

Each analysis (edit size, churn, rework, duplication, risk signals, missing co-change and
semantic similarity) gives a file a concern `c` on the integer scale `0 .. S`. We work with
the clearance `r = S - c`, the part of the scale that the analysis leaves unexplained.
The fused clearance of `n` channels is the exact fraction `prod rs / S ^ n`, and the fused
concern is `1 - prod rs / S ^ n`: a weighted noisy-OR in exact integer arithmetic.

We prove the properties the report relies on:
order independence, neutrality of an analysis that did not run, boundedness, monotonicity
(hence Pareto consistency of the ranking), dominance of the fused concern over each
channel, absorption of certain concern, and monotone bounded calibration of raw counts.
-/
namespace Evidence

/-- Product of clearances; the numerator of the fused clearance. -/
def prod : List Nat → Nat
  | [] => 1
  | r :: rs => r * prod rs

/-- Axiom of the model: every clearance lies on the scale `0 .. S`. -/
def OnScale (S : Nat) (rs : List Nat) : Prop := ∀ r ∈ rs, r ≤ S

/-- Theorem 1 (order independence): the analyses may be combined in any order. -/
theorem perm_invariant {rs ts : List Nat} (h : List.Perm rs ts) : prod rs = prod ts := by
  induction h with
  | nil => rfl
  | cons x _ ih => simp [prod, ih]
  | swap x y l => simp [prod, Nat.mul_left_comm]
  | trans _ _ ih₁ ih₂ => exact ih₁.trans ih₂

/-- Theorem 2 (boundedness): the fused clearance lies in `0 .. 1`. -/
theorem bounded (S : Nat) : ∀ rs : List Nat, OnScale S rs → prod rs ≤ S ^ rs.length
  | [], _ => by simp [prod]
  | r :: rs, h => by
    have hr : r ≤ S := h r (by simp)
    have tail : prod rs ≤ S ^ rs.length := bounded S rs (fun t ht => h t (by simp [ht]))
    calc prod (r :: rs) = r * prod rs := rfl
      _ ≤ S * S ^ rs.length := Nat.mul_le_mul hr tail
      _ = S ^ (r :: rs).length := by simp [Nat.pow_succ, Nat.mul_comm]

/-- Theorem 3 (neutrality): an analysis that did not run has clearance `S` and leaves the
fused fraction unchanged, compared by cross multiplication. -/
theorem neutral (S : Nat) (rs : List Nat) :
    prod (S :: rs) * S ^ rs.length = prod rs * S ^ (S :: rs).length := by
  simp [prod, Nat.pow_succ, Nat.mul_comm, Nat.mul_left_comm, Nat.mul_assoc]

/-- Pointwise order of two clearance profiles of equal length. -/
def Below : List Nat → List Nat → Prop
  | [], [] => True
  | r :: rs, t :: ts => r ≤ t ∧ Below rs ts
  | _, _ => False

/-- Theorem 4 (monotonicity and Pareto consistency): if every analysis finds file `f` at
least as concerning as file `g`, the fused concern of `f` is at least that of `g`. -/
theorem pareto : ∀ rs ts : List Nat, Below rs ts → prod rs ≤ prod ts
  | [], [], _ => Nat.le_refl 1
  | _ :: rs, _ :: ts, ⟨h, hs⟩ => Nat.mul_le_mul h (pareto rs ts hs)
  | [], _ :: _, h => False.elim h
  | _ :: _, [], h => False.elim h

/-- Theorem 5 (dominance): the fused concern is at least the concern of each channel. -/
theorem dominance (S r : Nat) (rs : List Nat) (h : OnScale S rs) :
    prod (r :: rs) ≤ r * S ^ rs.length :=
  Nat.mul_le_mul_left r (bounded S rs h)

/-- Dominance holds for a channel at any position, by order independence. -/
theorem dominance_mem (S r : Nat) (rs ts : List Nat) (hp : List.Perm rs (r :: ts))
    (h : OnScale S ts) : prod rs ≤ r * S ^ ts.length := by
  rw [perm_invariant hp]
  exact dominance S r ts h

/-- Theorem 6 (absorption): certain concern from one analysis is certain fused concern. -/
theorem absorbing (rs : List Nat) : prod (0 :: rs) = 0 := by simp [prod]

/-- Theorem 7 (stable ranking): a channel with the same clearance `s > 0` for every file,
such as an analysis that did not run, never reorders two files. -/
theorem order_preserved (s a b : Nat) (hs : 0 < s) : s * a ≤ s * b ↔ a ≤ b :=
  ⟨fun h => Nat.le_of_mul_le_mul_left h hs, Nat.mul_le_mul_left s⟩

/-- Calibration of a raw count `x` with half-saturation `k`: `S * x / (x + k)`. -/
def saturate (S k x : Nat) : Nat := S * x / (x + k)

/-- Lemma 8a: no evidence gives no concern. -/
theorem saturate_zero (S k : Nat) : saturate S k 0 = 0 := by simp [saturate]

/-- Lemma 8b: calibration stays on the scale. -/
theorem saturate_le (S k x : Nat) : saturate S k x ≤ S := by
  unfold saturate
  apply Nat.div_le_of_le_mul
  rw [Nat.mul_comm (x + k) S]
  exact Nat.mul_le_mul_left S (Nat.le_add_right x k)

/-- Lemma 8c: calibration is monotone, so more raw evidence never lowers the concern. -/
theorem saturate_mono (S k x y : Nat) (hk : 0 < k) (hxy : x ≤ y) :
    saturate S k x ≤ saturate S k y := by
  unfold saturate
  have hx : 0 < x + k := by omega
  have hy : 0 < y + k := by omega
  apply (Nat.le_div_iff_mul_le hy).2
  -- q * (x + k) ≤ S * x, and S * x * (y + k) ≤ S * y * (x + k).
  have hq : S * x / (x + k) * (x + k) ≤ S * x := Nat.div_mul_le_self _ _
  have cross : S * x * (y + k) ≤ S * y * (x + k) := by
    have : x * (y + k) ≤ y * (x + k) := by
      rw [Nat.mul_add, Nat.mul_add, Nat.mul_comm x y]
      exact Nat.add_le_add_left (Nat.mul_le_mul_right k hxy) _
    calc S * x * (y + k) = S * (x * (y + k)) := Nat.mul_assoc _ _ _
      _ ≤ S * (y * (x + k)) := Nat.mul_le_mul_left S this
      _ = S * y * (x + k) := (Nat.mul_assoc _ _ _).symm
  apply Nat.le_of_mul_le_mul_right _ hx
  calc S * x / (x + k) * (y + k) * (x + k)
      = S * x / (x + k) * (x + k) * (y + k) := Nat.mul_right_comm _ _ _
    _ ≤ S * x * (y + k) := Nat.mul_le_mul_right _ hq
    _ ≤ S * y * (x + k) := cross

/-- A weighted channel: concern `w * saturate S k x / S` with weight `w ≤ S`. -/
def concern (S w k x : Nat) : Nat := w * saturate S k x / S

/-- Lemma 9: a weighted channel stays on the scale and is monotone in its evidence. -/
theorem concern_le (S w k x : Nat) (hw : w ≤ S) : concern S w k x ≤ S := by
  unfold concern
  exact Nat.div_le_of_le_mul (Nat.mul_le_mul hw (saturate_le S k x))

/-- Division by a fixed positive scale preserves order. -/
theorem div_mono {a b : Nat} (S : Nat) (h : a ≤ b) : a / S ≤ b / S := by
  rcases Nat.eq_zero_or_pos S with hS | hS
  · simp [hS]
  · exact (Nat.le_div_iff_mul_le hS).2 (Nat.le_trans (Nat.div_mul_le_self a S) h)

theorem concern_mono (S w k x y : Nat) (hk : 0 < k) (hxy : x ≤ y) :
    concern S w k x ≤ concern S w k y :=
  div_mono S (Nat.mul_le_mul_left w (saturate_mono S k x y hk hxy))

end Evidence
