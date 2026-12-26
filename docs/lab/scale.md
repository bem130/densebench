<figure class="db-figure db-scale" data-playground aria-label="倍率の調整" hidden>
<div class="db-options">
<label>倍率 <input type="number" min="0.1" max="100000" step="any" value="100"> %</label>
<button type="button">100% に戻す</button>
<label>表示方式 <select><option value="auto">自動</option><option value="expand">拡張（広幅）</option><option value="pan">移動（狭幅）</option></select></label>
<output aria-live="off"></output>
</div>
<div class="db-scale-box">
<div class="db-rail" role="slider" aria-label="倍率（%）" aria-valuemin="0.1" aria-valuemax="100000" aria-valuenow="100" tabindex="0">
<div class="db-track"></div><div class="db-thumb"></div>
</div>
</div>
<figcaption>拡張時は目盛りの端を越えてドラッグする。移動時はつまみを端で保持する。許容範囲は 0.1～100,000% である。</figcaption>
</figure>
