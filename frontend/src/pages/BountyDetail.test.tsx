import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import BountyDetail from './BountyDetail';
import * as contract from '../lib/contract';

vi.mock('../lib/contract', () => ({
  getBounty: vi.fn(),
  listClaims: vi.fn(),
}));

const mockedGetBounty = vi.mocked(contract.getBounty);
const mockedListClaims = vi.mocked(contract.listClaims);

const bounty = {
  id: 42,
  repo: 'DepRadarOrg/DepRadar',
  issueNumber: 415,
  title: 'Add tests for bounty pages',
  description: 'Cover loading, empty, error and data states.',
  reward: '100',
  status: 'open',
  createdAt: '2024-01-01T00:00:00.000Z',
  deadline: '2024-02-01T00:00:00.000Z',
};

const claims = [
  {
    id: 1,
    bountyId: 42,
    claimant: 'GABC123',
    status: 'pending',
    createdAt: '2024-01-02T00:00:00.000Z',
  },
];

function renderPage(id: string | number = 42) {
  return render(
    <MemoryRouter initialEntries={[`/bounties/${id}`]}>
      <Routes>
        <Route path="/bounties/:id" element={<BountyDetail />} />
      </Routes>
    </MemoryRouter>,
  );
}

describe('BountyDetail', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('renders the loading skeleton while the bounty is pending', () => {
    mockedGetBounty.mockReturnValue(new Promise(() => {}));
    mockedListClaims.mockReturnValue(new Promise(() => {}));

    renderPage();

    expect(screen.getByTestId('bounty-detail-skeleton')).toBeInTheDocument();
  });

  it('renders the bounty-missing empty state when getBounty resolves null', async () => {
    mockedGetBounty.mockResolvedValue(null);
    mockedListClaims.mockResolvedValue([]);

    renderPage();

    expect(await screen.findByTestId('bounty-missing')).toBeInTheDocument();
  });

  it('renders ErrorState when getBounty rejects', async () => {
    mockedGetBounty.mockRejectedValue(new Error('network down'));
    mockedListClaims.mockResolvedValue([]);

    renderPage();

    expect(await screen.findByTestId('error-state')).toBeInTheDocument();
  });

  it('renders the bounty detail view and claims when data loads', async () => {
    mockedGetBounty.mockResolvedValue(bounty);
    mockedListClaims.mockResolvedValue(claims);

    renderPage();

    expect(await screen.findByText(bounty.title)).toBeInTheDocument();
    expect(screen.getByText(bounty.description)).toBeInTheDocument();
    expect(screen.getByText('GABC123')).toBeInTheDocument();
  });

  it('copies the bounty URL to the clipboard and shows feedback', async () => {
    mockedGetBounty.mockResolvedValue(bounty);
    mockedListClaims.mockResolvedValue(claims);

    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText },
      configurable: true,
    });

    const user = userEvent.setup();
    renderPage();

    const copyButton = await screen.findByRole('button', { name: /copy link/i });
    await user.click(copyButton);

    await waitFor(() => {
      expect(writeText).toHaveBeenCalledWith(
        expect.stringContaining('/bounties/42'),
      );
    });
    expect(await screen.findByText(/copied/i)).toBeInTheDocument();
  });
});