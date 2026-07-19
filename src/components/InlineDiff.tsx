// Diff từng ký tự (03_UI_DESIGN §2.3) — cắt tiền tố/hậu tố chung, tô phần giữa.

function split(a: string, b: string) {
  const A = [...a];
  const B = [...b];
  let start = 0;
  while (start < A.length && start < B.length && A[start] === B[start]) start++;
  let ea = A.length;
  let eb = B.length;
  while (ea > start && eb > start && A[ea - 1] === B[eb - 1]) {
    ea--;
    eb--;
  }
  return {
    pre: A.slice(0, start).join(""),
    aMid: A.slice(start, ea).join(""),
    bMid: B.slice(start, eb).join(""),
    post: A.slice(ea).join(""),
  };
}

export function InlineDiff({ actual, expected }: { actual: string; expected: string }) {
  const { pre, aMid, bMid, post } = split(actual, expected);
  return (
    <div className="diff">
      <div>
        <span className="muted">Hiện tại: </span>
        {pre}
        {aMid && <span className="del">{aMid}</span>}
        {post}
      </div>
      <div>
        <span className="muted">Đúng: </span>
        {pre}
        {bMid && <span className="ins">{bMid}</span>}
        {post}
      </div>
    </div>
  );
}
