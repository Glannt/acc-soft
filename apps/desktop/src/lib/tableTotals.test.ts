import { describe, expect, it } from 'vitest';

import type { SchemaColumn } from '../types';
import { nextTotalId, totalsColumns, totalsOf, totalsProblems } from './tableTotals';

const col = (key: string, type: SchemaColumn['type']): SchemaColumn => ({ key, label: key, type, required: false });
const left = [col('code', 'CODE'), col('line', 'MONEY'), col('qty', 'QUANTITY')];
const right = [col('amount', 'MONEY')];

describe('tableTotals (CR-034)', () => {
  it('reads the stored totals and drops malformed items', () => {
    expect(
      totalsOf({
        totals: [
          { id: 't1', name: 'A', columns: [{ side: 'left', column: 'line' }, { side: 'middle', column: 'x' }] },
          { name: 'no id' },
        ],
      }),
    ).toEqual([{ id: 't1', name: 'A', columns: [{ side: 'left', column: 'line' }] }]);
    expect(totalsOf({})).toEqual([]);
  });

  it('gives each total a new id', () => {
    expect(nextTotalId([{ id: 't1', name: '', columns: [] }, { id: 't3', name: '', columns: [] }])).toBe('t4');
  });

  it('lists what stops the draft, in words', () => {
    expect(totalsProblems([], left, right)).toEqual(['Thêm ít nhất một tổng.']);
    const ok = [
      { id: 't1', name: 'HDCT', columns: [{ side: 'left' as const, column: 'line' }] },
      { id: 't2', name: 'BC', columns: [{ side: 'right' as const, column: 'amount' }] },
    ];
    expect(totalsProblems(ok, left, right)).toEqual([]);
    expect(totalsProblems(ok, left, null)).toEqual(['BC: chưa nối bảng phải.']);
    expect(
      totalsProblems(
        [
          { id: 't1', name: 'X', columns: [{ side: 'left', column: 'line' }, { side: 'left', column: 'qty' }] },
          { id: 't2', name: 'x', columns: [{ side: 'left', column: 'code' }] },
        ],
        left,
        right,
      ),
    ).toEqual([
      'X: không cộng cột Tiền với cột Số lượng.',
      'x: trùng tên với tổng khác.',
      'x: cột “code” không phải Tiền hay Số lượng.',
    ]);
  });

  it('names the columns a check reads after the step', () => {
    expect(
      totalsColumns([{ id: 't1', name: 'Số lượng', columns: [{ side: 'left', column: 'qty' }] }], left, right),
    ).toEqual([{ key: 't1', label: 'Số lượng', type: 'QUANTITY', required: false }]);
  });
});
