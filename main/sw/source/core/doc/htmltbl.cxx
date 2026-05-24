/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/

// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"
#include "hintids.hxx"

//#define TEST_DELAYED_RESIZE

#ifdef TEST_DELAYED_RESIZE
#include <vcl/sound.hxx>
#endif
#include <vcl/wrkwin.hxx>
#include <vcl/svapp.hxx>
#include <sot/storage.hxx>
#include <fmtornt.hxx>
#include <fmtfsize.hxx>
#include <frmfmt.hxx>
#include <docary.hxx>
#include "ndtxt.hxx"
#include "doc.hxx"
#include "swtable.hxx"
#include "rootfrm.hxx"
#include "docsh.hxx"
#include "flyfrm.hxx"
#include "poolfmt.hxx"
#include "viewsh.hxx"
#include "tabfrm.hxx"
#include "viewopt.hxx"
#include "htmltbl.hxx"
#include "ndindex.hxx"
#include "switerator.hxx"

using namespace ::com::sun::star;


#define COLFUZZY 20
#define MAX_TABWIDTH (USHRT_MAX - 2001)

class SwHTMLTableLayoutConstraints
{
	sal_uInt16 nRow;					// Start-Zeile
	sal_uInt16 nCol;					// Start-Spalte
	sal_uInt16 nColSpan;				// COLSPAN der Zelle

	SwHTMLTableLayoutConstraints *pNext;		// die nächste Bedingung

	sal_uLong nMinNoAlign, nMaxNoAlign;	// Zwischenergebnisse AL-Pass 1

public:

	SwHTMLTableLayoutConstraints( sal_uLong nMin, sal_uLong nMax, sal_uInt16 nRow,
								sal_uInt16 nCol, sal_uInt16 nColSp );
	~SwHTMLTableLayoutConstraints();

	sal_uLong GetMinNoAlign() const { return nMinNoAlign; }
	sal_uLong GetMaxNoAlign() const { return nMaxNoAlign; }

	SwHTMLTableLayoutConstraints *InsertNext( SwHTMLTableLayoutConstraints *pNxt );
	sal_uInt16 GetColumn() const { return nCol; }
};

/* */

SwHTMLTableLayoutCnts::SwHTMLTableLayoutCnts( const SwStartNode *pSttNd,
										  SwHTMLTableLayout* pTab,
										  sal_Bool bNoBrTag,
										  SwHTMLTableLayoutCnts* pNxt ) :
	pNext( pNxt ), pBox( 0 ), pTable( pTab ), pStartNode( pSttNd ),
	nPass1Done( 0 ), nWidthSet( 0 ), bNoBreakTag( bNoBrTag )
{}

SwHTMLTableLayoutCnts::~SwHTMLTableLayoutCnts()
{
	delete pNext;
	delete pTable;
}

const SwStartNode *SwHTMLTableLayoutCnts::GetStartNode() const
{
	return pBox ? pBox->GetSttNd() : pStartNode;
}


/*
 */

SwHTMLTableLayoutCell::SwHTMLTableLayoutCell( SwHTMLTableLayoutCnts *pCnts,
										  sal_uInt16 nRSpan, sal_uInt16 nCSpan,
										  sal_uInt16 nWidth, sal_Bool bPrcWidth,
										  sal_Bool bNWrapOpt ) :
	pContents( pCnts ),
	nRowSpan( nRSpan ), nColSpan( nCSpan ),
	nWidthOption( nWidth ), bPrcWidthOption( bPrcWidth ),
	bNoWrapOption( bNWrapOpt )
{}

SwHTMLTableLayoutCell::~SwHTMLTableLayoutCell()
{
	if( nRowSpan==1 && nColSpan==1 )
	{
		delete pContents;
	}
}

/*
 */

SwHTMLTableLayoutColumn::SwHTMLTableLayoutColumn( sal_uInt16 nWidth,
												  sal_Bool bRelWidth,
												  sal_Bool bLBorder ) :
	nMinNoAlign(MINLAY), nMaxNoAlign(MINLAY), nAbsMinNoAlign(MINLAY),
	nMin(0), nMax(0),
	nAbsColWidth(0), nRelColWidth(0),
	nWidthOption( nWidth ), bRelWidthOption( bRelWidth ),
	bLeftBorder( bLBorder )
{}


/*
 */

SwHTMLTableLayoutConstraints::SwHTMLTableLayoutConstraints(
	sal_uLong nMin, sal_uLong nMax,	sal_uInt16 nRw,	sal_uInt16 nColumn, sal_uInt16 nColSp ):
	nRow( nRw ), nCol( nColumn ), nColSpan( nColSp ),
	pNext( 0 ),
	nMinNoAlign( nMin ), nMaxNoAlign( nMax )
{}

SwHTMLTableLayoutConstraints::~SwHTMLTableLayoutConstraints()
{
	delete pNext;
}




// Die Breiten der Umrandung werden zunächst wie in Netscape berechnet:
// Äußere Umrandung: BORDER + CELLSPACING + CELLPADDING
// Innere Umrandung: CELLSPACING + CELLPADDING
// Allerdings wird die Breite der Umrandung im SW trotzdem beachtet, wenn
// bSwBorders gesetzt ist, damit nicht fälschlich umgebrochen wird.
// MIB 27.6.97: Dabei muss auch der Abstand zum Inhalt berücksichtigt werden,
// und zwar auch dann, wenn wenn nur die gegenüberliegende Seite
// eine Umrandung hat.
sal_uInt16 SwHTMLTableLayout::GetLeftCellSpace( sal_uInt16 nCol, sal_uInt16 nColSpan,
											sal_Bool bSwBorders ) const
{
	sal_uInt16 nSpace = nCellSpacing + nCellPadding;

	if( nCol == 0 )
	{
		nSpace = nSpace + nBorder;

		if( bSwBorders && nSpace < nLeftBorderWidth )
			nSpace = nLeftBorderWidth;
	}
	else if( bSwBorders )
	{
		if( GetColumn(nCol)->HasLeftBorder() )
		{
			if( nSpace < nBorderWidth )
				nSpace = nBorderWidth;
		}
		else if( nCol+nColSpan == nCols && nRightBorderWidth &&
				 nSpace < MIN_BORDER_DIST )
		{
			ASSERT( !nCellPadding, "GetLeftCellSpace: CELLPADDING!=0" );
			// Wenn die Gegenüberliegende Seite umrandet ist müssen
			// wir zumindest den minimalen Abstand zum Inhalt
			// berücksichtigen. (Könnte man zusätzlich auch an
			// nCellPadding festmachen.)
			nSpace = MIN_BORDER_DIST;
		}
	}

	return nSpace;
}

sal_uInt16 SwHTMLTableLayout::GetRightCellSpace( sal_uInt16 nCol, sal_uInt16 nColSpan,
											 sal_Bool bSwBorders ) const
{
	sal_uInt16 nSpace = nCellPadding;

	if( nCol+nColSpan == nCols )
	{
		nSpace += nBorder + nCellSpacing;
		if( bSwBorders && nSpace < nRightBorderWidth )
			nSpace = nRightBorderWidth;
	}
	else if( bSwBorders && GetColumn(nCol)->HasLeftBorder() &&
			 nSpace < MIN_BORDER_DIST )
	{
		ASSERT( !nCellPadding, "GetRightCellSpace: CELLPADDING!=0" );
		// Wenn die Gegenüberliegende Seite umrandet ist müssen
		// wir zumindest den minimalen Abstand zum Inhalt
		// berücksichtigen. (Könnte man zusätzlich auch an
		// nCellPadding festmachen.)
		nSpace = MIN_BORDER_DIST;
	}

	return nSpace;
}

void SwHTMLTableLayout::AddBorderWidth( sal_uLong &rMin, sal_uLong &rMax,
										sal_uLong &rAbsMin,
										sal_uInt16 nCol, sal_uInt16 nColSpan,
										sal_Bool bSwBorders ) const
{
	sal_uLong nAdd = GetLeftCellSpace( nCol, nColSpan, bSwBorders ) +
				 GetRightCellSpace( nCol, nColSpan, bSwBorders );

	rMin += nAdd;
	rMax += nAdd;
	rAbsMin += nAdd;
}

void SwHTMLTableLayout::SetBoxWidth( SwTableBox *pBox, sal_uInt16 nCol,
							 sal_uInt16 nColSpan ) const
{
	SwFrmFmt *pFrmFmt = pBox->GetFrmFmt();

	// die Breite der Box berechnen
	SwTwips nFrmWidth = 0;
	while( nColSpan-- )
		nFrmWidth += GetColumn( nCol++ )->GetRelColWidth();

	// und neu setzen

	pFrmFmt->SetFmtAttr( SwFmtFrmSize( ATT_VAR_SIZE, nFrmWidth, 0 ));
}

void SwHTMLTableLayout::GetAvail( sal_uInt16 nCol, sal_uInt16 nColSpan,
								  sal_uInt16& rAbsAvail, sal_uInt16& rRelAvail ) const
{
	rAbsAvail = 0;
	rRelAvail = 0;
	for( sal_uInt16 i=nCol; i<nCol+nColSpan;i++ )
	{
		const SwHTMLTableLayoutColumn *pColumn = GetColumn(i);
		rAbsAvail = rAbsAvail + pColumn->GetAbsColWidth();
		rRelAvail = rRelAvail + pColumn->GetRelColWidth();
	}
}

sal_uInt16 SwHTMLTableLayout::GetBrowseWidthByVisArea( const SwDoc& rDoc )
{
	ViewShell *pVSh = 0;
	rDoc.GetEditShell( &pVSh );
	if( pVSh )
	{
		return (sal_uInt16)pVSh->GetBrowseWidth();
	}

	return 0;
}

sal_uInt16 SwHTMLTableLayout::GetBrowseWidth( const SwDoc& rDoc )
{
	// Wenn ein Layout da ist, koennen wir die Breite dort herholen.
	const SwRootFrm *pRootFrm = rDoc.GetCurrentLayout();	//swmod 080218
	if( pRootFrm )
	{
		const SwFrm *pPageFrm = pRootFrm->GetLower();
		if( pPageFrm )
			return (sal_uInt16)pPageFrm->Prt().Width();
	}

	// --> OD 2010-05-12 #i91658#
	// Assertion removed which state that no browse width is available.
	// Investigation reveals that all calls can handle the case that no browse
	// width is provided.
	return GetBrowseWidthByVisArea( rDoc );
	// <--
}

sal_uInt16 SwHTMLTableLayout::GetBrowseWidthByTabFrm(
	const SwTabFrm& rTabFrm ) const
{
	SwTwips nWidth = 0;

	const SwFrm *pUpper = rTabFrm.GetUpper();
	if( MayBeInFlyFrame() && pUpper->IsFlyFrm() &&
		((const SwFlyFrm *)pUpper)->GetAnchorFrm() )
	{
		// Wenn die Tabelle in einem selbst angelegten Rahmen steht, dann ist
		// die Breite Ankers und nicht die Breite Rahmens von Bedeutung.
		// Bei Absatz-gebundenen Rahmen werden Absatz-Einzüge nicht beachtet.
		const SwFrm *pAnchor = ((const SwFlyFrm *)pUpper)->GetAnchorFrm();
		if( pAnchor->IsTxtFrm() )
			nWidth = pAnchor->Frm().Width();
		else
			nWidth = pAnchor->Prt().Width();
	}
	else
	{
		nWidth = pUpper->Prt().Width();
	}

	SwTwips nUpperDummy = 0;
	long nRightOffset = 0,
		 nLeftOffset  = 0;
	rTabFrm.CalcFlyOffsets( nUpperDummy, nLeftOffset, nRightOffset );
	nWidth -= (nLeftOffset + nRightOffset);

	return nWidth < USHRT_MAX ? static_cast<sal_uInt16>(nWidth) : USHRT_MAX;
}

sal_uInt16 SwHTMLTableLayout::GetBrowseWidthByTable( const SwDoc& rDoc ) const
{
	sal_uInt16 nBrowseWidth = 0;
	SwTabFrm* pFrm = SwIterator<SwTabFrm,SwFmt>::FirstElement( *pSwTable->GetFrmFmt() );
	if( pFrm )
	{
		nBrowseWidth = GetBrowseWidthByTabFrm( *pFrm );
	}
	else
	{
		nBrowseWidth = SwHTMLTableLayout::GetBrowseWidth( rDoc );
	}

	return nBrowseWidth;
}




void SwHTMLTableLayout::AutoLayoutPass1()
{
	nPass1Done++;

	ClearPass1Info();

	sal_Bool bFixRelWidths = sal_False;
	sal_uInt16 i;

	SwHTMLTableLayoutConstraints *pConstraints = 0;

	for( i=0; i<nCols; i++ )
	{
		SwHTMLTableLayoutColumn *pColumn = GetColumn( i );
		pColumn->ClearPass1Info( !HasColTags() );
		sal_uInt16 nMinColSpan = USHRT_MAX; // Spaltenzahl, auf die sich dir
										// berechnete Breite bezieht
		sal_uInt16 nColSkip = USHRT_MAX;	// Wie viele Spalten müssen
										// übersprungen werden

		for( sal_uInt16 j=0; j<nRows; j++ )
		{
			SwHTMLTableLayoutCell *pCell = GetCell(j,i);
			SwHTMLTableLayoutCnts *pCnts = pCell->GetContents();

		}

		ASSERT( nMinColSpan>0 && nColSkip>0 && nColSkip <= nMinColSpan,
				"Layout Pass 1: Da werden Spalten vergessen!" );
		ASSERT( nMinColSpan!=USHRT_MAX,
				"Layout Pass 1: unnoetiger Schleifendurchlauf oder Bug" );

		if( 1==nMinColSpan )
		{
			// es gibt Zellen mit COLSPAN 1 und demnach auch sinnvolle
			// Werte in pColumn

			// Werte anhand folgender Tabelle (Netscape 4.0 pv 3) übernehmen:
			//
			// WIDTH:			kein COLS		COLS
			//
			// keine			min = min		min = absmin
			//					max = max		max = max
			//
			// >= min			min = min		min = width
			//					max = width		max = width
			//
			// >= absmin		min = width(*)	min = width
			//					max = width		max = width
			//
			// < absmin			min = absmin	min = absmin
			//					max = absmin	max = absmin
			//
			// (*) Netscape benutzt hier die Mindestbreite ohne einen
			//     Umbruch vor der letzten Grafik. Haben wir (noch?) nicht,
			//     also belassen wir es bei width.^

			if( pColumn->GetWidthOption() && !pColumn->IsRelWidthOption() )
			{
				// absolute Breiten als Minimal- und Maximalbreite
				// übernehmen.
				sal_uLong nAbsWidth = pColumn->GetWidthOption();
				sal_uLong nDummy = 0, nDummy2 = 0;
				AddBorderWidth( nAbsWidth, nDummy, nDummy2, i, 1, sal_False );

				if( nAbsWidth >= pColumn->GetMinNoAlign() )
				{
					pColumn->SetMinMax( nAbsWidth, nAbsWidth );
				}
				else
				{
					pColumn->SetMinMax( pColumn->GetAbsMinNoAlign(),
										pColumn->GetAbsMinNoAlign() );
				}
			}
			else
			{
		// Erstmal muss die Breite analog zu den den Spaltenbreiten
		// aufbereitet werden
		sal_uInt16 nCol = pConstr->GetColumn();
		sal_uInt16 nColSpan = pConstr->GetColSpan();
		sal_uLong nConstrMin = pConstr->GetMinNoAlign();
		sal_uLong nConstrMax = pConstr->GetMaxNoAlign();

		// jetzt holen wir uns die bisherige Breite der überspannten
		// Spalten
		sal_uLong nColsMin = 0;
		sal_uLong nColsMax = 0;
		for( sal_uInt16 j=nCol; j<nCol+nColSpan; j++ )
		{
			SwHTMLTableLayoutColumn *pColumn = GetColumn( j );
			nColsMin += pColumn->GetMin();
			nColsMax += pColumn->GetMax();
		}

		if( nColsMin<nConstrMin )
		{
			// den Minimalwert anteilig auf die Spalten verteilen
			sal_uLong nMinD = nConstrMin-nColsMin;

			if( nConstrMin > nColsMax )
			{
				// Anteilig anhand der Mindestbreiten
				sal_uInt16 nEndCol = nCol+nColSpan;
				sal_uLong nDiff = nMinD;
				for( sal_uInt16 ic=nCol; ic<nEndCol; ic++ )
				{
					SwHTMLTableLayoutColumn *pColumn = GetColumn( ic );

					sal_uLong nColMin = pColumn->GetMin();
					sal_uLong nColMax = pColumn->GetMax();

					nMin -= nColMin;
					sal_uLong nAdd = ic<nEndCol-1 ? (nColMin * nMinD) / nColsMin
											 : nDiff;
					nColMin += nAdd;
					nMin += nColMin;
					ASSERT( nDiff >= nAdd, "Ooops: nDiff stimmt nicht mehr" );
					nDiff -= nAdd;

					if( nColMax < nColMin )
					{
						nMax -= nColMax;
						nColsMax -= nColMax;
						nColMax = nColMin;
						nMax += nColMax;
						nColsMax += nColMax;
					}

					pColumn->SetMinMax( nColMin, nColMax );
				}
			}
			else
			{
				// Anteilig anhand der Differenz zwischen Max und Min
				for( sal_uInt16 ic=nCol; ic<nCol+nColSpan; ic++ )
				{
					SwHTMLTableLayoutColumn *pColumn = GetColumn( ic );

					sal_uLong nDiff = pColumn->GetMax()-pColumn->GetMin();
					if( nMinD < nDiff )
						nDiff = nMinD;

					pColumn->AddToMin( nDiff );

					ASSERT( pColumn->GetMax() >= pColumn->GetMin(),
							"Wieso ist die SPalte auf einmal zu schmal?" )

					nMin += nDiff;
					nMinD -= nDiff;
				}
			}
		}

		if( !HasColTags() && nColsMax<nConstrMax )
		{
			sal_uLong nMaxD = nConstrMax-nColsMax;

			for( sal_uInt16 ic=nCol; ic<nCol+nColSpan; ic++ )
			{
				SwHTMLTableLayoutColumn *pColumn = GetColumn( ic );

				nMax -= pColumn->GetMax();

				pColumn->AddToMax( (pColumn->GetMax() * nMaxD) / nColsMax );

				nMax += pColumn->GetMax();
			}
		}

		pConstr = pConstr->GetNext();
	}


	if( bFixRelWidths )
	{
		if( HasColTags() )
		{
			// Zum Anpassen der relativen Breiten werden im 1. Schritt die
			// Minimalbreiten aller anzupassenden Zellen jeweils mit der
			// relativen Breite einer Spalte multipliziert. Dadurch stimmen
			// dann die Breitenverhältnisse der Spalten untereinander.
			// Außerdem wird der Faktor berechnet, um den die Zelle dadurch
			// breiter geworden ist als die Minimalbreite.
			// Im 2. Schritt werden dann die berechneten Breiten durch diesen
			// Faktor geteilt. Dadurch bleibt die Breite (mind.) einer Zelle
			// erhalten und dient als Ausgangsbasis für die andern Breiten.
			// Es werden auch hier nur die Maximalbreiten beeinflusst!

			sal_uLong nAbsMin = 0;	// absolute Min-Breite alter Spalten mit
								// relativer Breite
			sal_uLong nRel = 0;		// Summe der relativen Breiten aller Spalten
			for( i=0; i<nCols; i++ )
			{
				SwHTMLTableLayoutColumn *pColumn = GetColumn( i );
				if( pColumn->IsRelWidthOption() && pColumn->GetWidthOption() )
				{
					nAbsMin += pColumn->GetMin();
					nRel += pColumn->GetWidthOption();
				}
			}

			sal_uLong nQuot = ULONG_MAX;
			for( i=0; i<nCols; i++ )
			{
				SwHTMLTableLayoutColumn *pColumn = GetColumn( i );
				if( pColumn->IsRelWidthOption() )
				{
					nMax -= pColumn->GetMax();
					if( pColumn->GetWidthOption() && pColumn->GetMin() )
					{
						pColumn->SetMax( nAbsMin * pColumn->GetWidthOption() );
						sal_uLong nColQuot = pColumn->GetMax() / pColumn->GetMin();
						if( nColQuot<nQuot )
							nQuot = nColQuot;
					}
				}
			}
			ASSERT( 0==nRel || nQuot!=ULONG_MAX,
					"Wo sind die relativen Spalten geblieben?" );
			for( i=0; i<nCols; i++ )
			{
				SwHTMLTableLayoutColumn *pColumn = GetColumn( i );
				if( pColumn->IsRelWidthOption() )
				{
					if( pColumn->GetWidthOption() )
						pColumn->SetMax( pColumn->GetMax() / nQuot );
					else
						pColumn->SetMax( pColumn->GetMin() );
					ASSERT( pColumn->GetMax() >= pColumn->GetMin(),
							"Maximale Spaltenbreite kleiner als Minimale" );
					nMax += pColumn->GetMax();
				}
			}
		}
		else
		{
			sal_uInt16 nRel = 0;		// Summe der relativen Breiten aller Spalten
			sal_uInt16 nRelCols = 0;	// Anzahl Spalten mit relativer Angabe
			sal_uLong nRelMax = 0;		// Anteil am Maximum dieser Spalten
			for( i=0; i<nCols; i++ )
			{
				ASSERT( nRel<=100, "relative Breite aller Spalten>100%" );
				SwHTMLTableLayoutColumn *pColumn = GetColumn( i );
				if( pColumn->IsRelWidthOption() && pColumn->GetWidthOption() )
				{
					// Sicherstellen, dass die relativen breiten nicht
					// über 100% landen
					sal_uInt16 nColWidth = pColumn->GetWidthOption();
					if( nRel+nColWidth > 100 )
					{
						nColWidth = 100 - nRel;
						pColumn->SetWidthOption( nColWidth, sal_True, sal_False );
					}
					nRelMax += pColumn->GetMax();
					nRel = nRel + nColWidth;
					nRelCols++;
				}
				else if( !pColumn->GetMin() )
				{
					// Die Spalte ist leer (wurde also ausschließlich
					// durch COLSPAN erzeugt) und darf deshalb auch
					// keine %-Breite zugewiesen bekommen.
					nRelCols++;
				}
			}

			// Eventuell noch vorhandene Prozente werden auf die Spalten ohne
			// eine Breiten-Angabe verteilt. Wie in Netscape werden die
			// verbleibenden Prozente entsprechend der Verhältnisse
			// der Maximalbreiten der in Frage kommenden Spalten
			// untereinander verteilt.
			// ??? Wie berücksichtigen bei den Maximalbreiten auch Spalten
			// mit fester Breite. Ist das richtig???
			if( nRel < 100 && nRelCols < nCols )
			{
				sal_uInt16 nRelLeft = 100 - nRel;
				sal_uLong nFixMax = nMax - nRelMax;
				for( i=0; i<nCols; i++ )
				{
					SwHTMLTableLayoutColumn *pColumn = GetColumn( i );
					if( !pColumn->IsRelWidthOption() &&
						!pColumn->GetWidthOption() &&
						pColumn->GetMin() )
					{
						// den Rest bekommt die nächste Spalte
						sal_uInt16 nColWidth =
							(sal_uInt16)((pColumn->GetMax() * nRelLeft) / nFixMax);
						pColumn->SetWidthOption( nColWidth, sal_True, sal_False );
					}
				}
			}

			// nun die Maximalbreiten entsprechend anpassen
			sal_uLong nQuotMax = ULONG_MAX;
			sal_uLong nOldMax = nMax;
			nMax = 0;
			for( i=0; i<nCols; i++ )
			{
				// Spalten mit %-Angaben werden entsprechend angepasst.
				// Spalten, die
				// - keine %-Angabe besitzen und in einer Tabelle mit COLS
				//   oder WIDTH vorkommen, oder
				// - als Breite 0% angegeben haben erhalten die Minimalbreite
				SwHTMLTableLayoutColumn *pColumn = GetColumn( i );
				if( pColumn->IsRelWidthOption() && pColumn->GetWidthOption() )
				{
					sal_uLong nNewMax;
					sal_uLong nColQuotMax;
					if( !nWidthOption )
					{
						nNewMax = nOldMax * pColumn->GetWidthOption();
						nColQuotMax = nNewMax / pColumn->GetMax();
					}
					else
					{
						nNewMax = nMin * pColumn->GetWidthOption();
						nColQuotMax = nNewMax / pColumn->GetMin();
					}
					pColumn->SetMax( nNewMax );
					if( nColQuotMax < nQuotMax )
						nQuotMax = nColQuotMax;
				}
				else if( HasColsOption() || nWidthOption ||
						 (pColumn->IsRelWidthOption() &&
						  !pColumn->GetWidthOption()) )
					pColumn->SetMax( pColumn->GetMin() );
			}
			// und durch den Quotienten teilen
			ASSERT( nQuotMax!=ULONG_MAX, "Wo sind die relativen Spalten geblieben?" );
			for( i=0; i<nCols; i++ )
			{
				SwHTMLTableLayoutColumn *pColumn = GetColumn( i );
				if( pColumn->IsRelWidthOption() && pColumn->GetWidthOption() )
				{
					if( pColumn->GetWidthOption() )
					{
						pColumn->SetMax( pColumn->GetMax() / nQuotMax );
						ASSERT( pColumn->GetMax() >= pColumn->GetMin(),
								"Minimalbreite ein Spalte Groesser Maximum" );
						if( pColumn->GetMax() < pColumn->GetMin() )
							pColumn->SetMax( pColumn->GetMin() );
					}
				}
				nMax += pColumn->GetMax();
			}
		}
	}

	delete pConstraints;
}

// nAbsAvail ist der verfügbare Platz in TWIPS.
// nRelAvail ist der auf USHRT_MAX bezogene verfügbare Platz oder 0
// nAbsSpace ist der Anteil von nAbsAvail, der durch der umgebende Zelle
//           für die Umrandung und den Abstand zum Inhalt reserviert ist.
void SwHTMLTableLayout::AutoLayoutPass2( sal_uInt16 nAbsAvail, sal_uInt16 nRelAvail,
										 sal_uInt16 nAbsLeftSpace,
										 sal_uInt16 nAbsRightSpace,
										 sal_uInt16 nParentInhAbsSpace )
{
	// Erstmal führen wie jede Menge Plausibilitäts-Test durch

	// Eine absolute zur Verfügung stehende Breite muss immer übergeben
	// werden.
	ASSERT( nAbsAvail, "AutoLayout Pass 2: Keine absolute Breite gegeben" );

	// Eine relative zur Verfügung stehende Breite darf nur und muss für
	// Tabellen in Tabellen übergeben
	ASSERT( IsTopTable() == (nRelAvail==0),
			"AutoLayout Pass 2: Rel. Breite bei Tab in Tab oder umgekehrt" );

	// Die Minimalbreite der Tabelle darf natürlich nie größer sein
	// als das die Maximalbreite.
	ASSERT( nMin<=nMax, "AutoLayout Pass2: nMin > nMax" );

	// Die verfügbare Breite, für die die Tabelle berechnet wurde, merken.
	// (Dies ist ein guter Ort, denn hier kommen wir bei der Erstberechnung
	// der Tabelle aus dem Parser und bei jedem _Resize-Aufruf vorbei.)
	nLastResizeAbsAvail = nAbsAvail;

	// Schritt 1: Der verfügbare Platz wird an linke/rechte Ränder,
	// vorhandene Filler-Zellen und Abstände angepasst

	// Abstand zum Inhalt und Umrandung
	sal_uInt16 nAbsLeftFill = 0, nAbsRightFill = 0;
	if( !IsTopTable() &&
		GetMin() + nAbsLeftSpace + nAbsRightSpace <= nAbsAvail )
	{
		nAbsLeftFill = nAbsLeftSpace;
		nAbsRightFill = nAbsRightSpace;
	}

	// Linker und rechter Abstand
	if( nLeftMargin || nRightMargin )
	{
		if( IsTopTable() )
		{
			// für die Top-Table berücksichtigen wir die Ränder immer,
			// denn die Minimalbreite der Tabelle wird hier nie unterschritten
			nAbsAvail -= (nLeftMargin + nRightMargin);
		}
		else if( GetMin() + nLeftMargin + nRightMargin <= nAbsAvail )
		{
			// sonst berücksichtigen wir die Ränder nur, wenn auch Platz
			// für sie da ist (nMin ist hier bereits berechnet!)
			nAbsLeftFill = nAbsLeftFill + nLeftMargin;
			nAbsRightFill = nAbsRightFill + nRightMargin;
		}
	}

	// Filler-Zellen
	if( !IsTopTable() )
	{
		if( pLeftFillerBox && nAbsLeftFill<MINLAY+nInhLeftBorderWidth )
			nAbsLeftFill = MINLAY+nInhLeftBorderWidth;
		if( pRightFillerBox && nAbsRightFill<MINLAY+nInhRightBorderWidth )
			nAbsRightFill = MINLAY+nInhRightBorderWidth;
	}

	// Anpassen des verfügbaren Platzes.
	nRelLeftFill = 0;
	nRelRightFill = 0;
	if( !IsTopTable() && (nAbsLeftFill>0 || nAbsRightFill) )
	{
		sal_uLong nAbsLeftFillL = nAbsLeftFill, nAbsRightFillL = nAbsRightFill;

		nRelLeftFill = (sal_uInt16)((nAbsLeftFillL * nRelAvail) / nAbsAvail);
		nRelRightFill = (sal_uInt16)((nAbsRightFillL * nRelAvail) / nAbsAvail);

		nAbsAvail -= (nAbsLeftFill + nAbsRightFill);
		if( nRelAvail )
			nRelAvail -= (nRelLeftFill + nRelRightFill);
	}


	// Schritt 2: Die absolute Tabellenbreite wird berechnet.
	sal_uInt16 nAbsTabWidth = 0;
	bUseRelWidth = sal_False;
	if( nWidthOption )
	{
		if( bPrcWidthOption )
		{
			ASSERT( nWidthOption<=100, "Prozentangabe zu groß" );
			if( nWidthOption > 100 )
				nWidthOption = 100;

			// Die absolute Breite entspricht den angegeben Prozent der
			// zur Verfügung stehenden Breite.
			// Top-Tabellen bekommen nur eine relative Breite, wenn der
			// verfügbare Platz *echt größer* ist als die Minimalbreite.
			// ACHTUNG: Das "echte größer" ist nötig, weil der Wechsel
			// von einer relativen Breite zu einer absoluten Breite durch
			// Resize sonst zu einer Endlosschleife führt.
			// Weil bei Tabellen in Rahmen kein Resize aufgerufen wird,
			// wenn der Rahmen eine nicht-relative Breite besitzt, können
			// wir da solche Spielchen nicht spielen
			// MIB 19.2.98: Wegen fix #47394# spielen wir solche Spielchen
			// jetzt doch. Dort war eine Grafik in einer 1%-breiten
			// Tabelle und hat da natürlich nicht hineingepasst.
			nAbsTabWidth = (sal_uInt16)( ((sal_uLong)nAbsAvail * nWidthOption) / 100 );
			if( IsTopTable() &&
				( /*MayBeInFlyFrame() ||*/ (sal_uLong)nAbsTabWidth > nMin ) )
			{
				nRelAvail = USHRT_MAX;
				bUseRelWidth = sal_True;
			}
		}
		else
		{
			nAbsTabWidth = nWidthOption;
			if( nAbsTabWidth > MAX_TABWIDTH )
				nAbsTabWidth = MAX_TABWIDTH;

			// Tabellen in Tabellen dürfen niemals breiter werden als der
			// verfügbare Platz.
			if( !IsTopTable() && nAbsTabWidth > nAbsAvail )
				nAbsTabWidth = nAbsAvail;
		}
	}

	ASSERT( IsTopTable() || nAbsTabWidth<=nAbsAvail,
			"AutoLayout Pass2: nAbsTabWidth > nAbsAvail für Tab in Tab" );
	ASSERT( !nRelAvail || nAbsTabWidth<=nAbsAvail,
			"AutoLayout Pass2: nAbsTabWidth > nAbsAvail für relative Breite" );

	// Catch für die beiden Asserts von oben (man weiß ja nie!)
	if( (!IsTopTable() || nRelAvail>0) && nAbsTabWidth>nAbsAvail )
		nAbsTabWidth = nAbsAvail;


	// Schritt 3: Bestimmen der Spaltenbreiten und ggf. auch der
	// absoluten und relativen Tabellenbreiten.
	if( (!IsTopTable() && nMin > (sal_uLong)nAbsAvail) ||
		nMin > MAX_TABWIDTH )
	{
		// Wenn
		// - das Minimum einer inneren Tabelle größer ist als der
		//   verfügbare Platz, oder
		// - das Minimum einer Top-Table größer ist als USHRT_MAX
		// muss die Tabelle an den verfügbaren Platz bzw. USHRT_MAX
		// abgepasst werden. Dabei bleiben die Verhältnisse der Breiten
		// untereinander erhalten.

		nAbsTabWidth = IsTopTable() ? MAX_TABWIDTH : nAbsAvail;
		nRelTabWidth = (nRelAvail ? nRelAvail : nAbsTabWidth );

		// First of all, we check whether we can fit the layout constrains,
		// that are: Every cell's width excluding the borders must be at least
		// MINLAY:

		sal_uLong nRealMin = 0;
		for( sal_uInt16 i=0; i<nCols; i++ )
		{
			sal_uLong nRealColMin = MINLAY, nDummy1, nDummy2;
			AddBorderWidth( nRealColMin, nDummy1, nDummy2, i, 1 );
			nRealMin += nRealColMin;
		}
		if( (nRealMin >= nAbsTabWidth) || (nRealMin >= nMin) )
		{
			// "Nichts geht mehr". We cannot get the minimum column widths
			// the layout wants to have.

			sal_uInt16 nAbs = 0, nRel = 0;
			SwHTMLTableLayoutColumn *pColumn;
			for( sal_uInt16 i=0; i<nCols-1; i++ )
			{
				pColumn = GetColumn( i );
				sal_uLong nColMin = pColumn->GetMin();
				if( nColMin <= USHRT_MAX )
				{
					pColumn->SetAbsColWidth(
						(sal_uInt16)((nColMin * nAbsTabWidth) / nMin) );
					pColumn->SetRelColWidth(
						(sal_uInt16)((nColMin * nRelTabWidth) / nMin) );
				}
				else
				{
					double nColMinD = nColMin;
					pColumn->SetAbsColWidth(
						(sal_uInt16)((nColMinD * nAbsTabWidth) / nMin) );
					pColumn->SetRelColWidth(
						(sal_uInt16)((nColMinD * nRelTabWidth) / nMin) );
				}

				nAbs = nAbs + (sal_uInt16)pColumn->GetAbsColWidth();
				nRel = nRel + (sal_uInt16)pColumn->GetRelColWidth();
			}
			pColumn = GetColumn( nCols-1 );
			pColumn->SetAbsColWidth( nAbsTabWidth - nAbs );
			pColumn->SetRelColWidth( nRelTabWidth - nRel );
		}
		else
		{
			sal_uLong nDistAbs = nAbsTabWidth - nRealMin;
			sal_uLong nDistRel = nRelTabWidth - nRealMin;
			sal_uLong nDistMin = nMin - nRealMin;
			sal_uInt16 nAbs = 0, nRel = 0;
			SwHTMLTableLayoutColumn *pColumn;
			for( sal_uInt16 i=0; i<nCols-1; i++ )
			{
				pColumn = GetColumn( i );
				sal_uLong nColMin = pColumn->GetMin();
				sal_uLong nRealColMin = MINLAY, nDummy1, nDummy2;
				AddBorderWidth( nRealColMin, nDummy1, nDummy2, i, 1 );

				if( nColMin <= USHRT_MAX )
				{
					pColumn->SetAbsColWidth(
						(sal_uInt16)((((nColMin-nRealColMin) * nDistAbs) / nDistMin) + nRealColMin) );
					pColumn->SetRelColWidth(
						(sal_uInt16)((((nColMin-nRealColMin) * nDistRel) / nDistMin) + nRealColMin) );
				}
				else
				{
					double nColMinD = nColMin;
					pColumn->SetAbsColWidth(
						(sal_uInt16)((((nColMinD-nRealColMin) * nDistAbs) / nDistMin) + nRealColMin) );
					pColumn->SetRelColWidth(
						(sal_uInt16)((((nColMinD-nRealColMin) * nDistRel) / nDistMin) + nRealColMin) );
				}

				nAbs = nAbs + (sal_uInt16)pColumn->GetAbsColWidth();
				nRel = nRel + (sal_uInt16)pColumn->GetRelColWidth();
			}
			pColumn = GetColumn( nCols-1 );
			pColumn->SetAbsColWidth( nAbsTabWidth - nAbs );
			pColumn->SetRelColWidth( nRelTabWidth - nRel );
		}
	}
	else if( nMax <= (sal_uLong)(nAbsTabWidth ? nAbsTabWidth : nAbsAvail) )
	{
		// Wenn
		// - die Tabelle eine fixe Breite besitzt und das Maximum der
		//   Tabelle kleiner ist, oder
		// - das Maximum kleiner ist als der verfügbare Platz
		// kann das Maximum direkt übernommen werden bzw. die Tabelle nur
		// unter Berücksichtigung des Maximums an die fixe Breite
		// angepasst werden.

		// Keine fixe Breite, dann das Maximum nehmen.
		if( !nAbsTabWidth )
			nAbsTabWidth = (sal_uInt16)nMax;

		// Eine Top-Table darf auch breiter werden als der verfügbare Platz.
		if( nAbsTabWidth > nAbsAvail )
		{
			ASSERT( IsTopTable(),
					"Tabelle in Tabelle soll breiter werden als umgebende Zelle" );
			nAbsAvail = nAbsTabWidth;
		}

		// Nur den Anteil der relativen Breite verwenden, der auch für
		// die absolute Breite verwendet würde.
		sal_uLong nAbsTabWidthL = nAbsTabWidth;
		nRelTabWidth =
			( nRelAvail ? (sal_uInt16)((nAbsTabWidthL * nRelAvail) / nAbsAvail)
						: nAbsTabWidth );

		// Gibt es Spalten mit und Spalten ohne %-Angabe?
		sal_uLong nFixMax = nMax;
		for( sal_uInt16 i=0; i<nCols; i++ )
		{
			const SwHTMLTableLayoutColumn *pColumn = GetColumn( i );
			if( pColumn->IsRelWidthOption() && pColumn->GetWidthOption()>0 )
				nFixMax -= pColumn->GetMax();
		}

		if( nFixMax > 0 && nFixMax < nMax )
		{
			// ja, dann den zu verteilenden Platz nur auf die Spalten
			// mit %-Angabe verteilen.

			// In diesem (und nur in diesem) Fall gibt es Spalten,
			// die ihre Maximalbreite genau einhalten, also weder
			// schmaler noch breiter werden. Beim zurückrechnen der
			// absoluten Breite aus der relativen Breite kann es
			// zu Rundungsfehlern kommen (bug #45598#). Um die auszugleichen
			// werden zuerst die fixen Breiten entsprechend korrigiert
			// eingestellt und erst danach die relativen.

			sal_uInt16 nAbs = 0, nRel = 0;
			sal_uInt16 nFixedCols = 0;
			sal_uInt16 i;

			for( i = 0; i < nCols; i++ )
			{
				SwHTMLTableLayoutColumn *pColumn = GetColumn( i );
				if( !pColumn->IsRelWidthOption() || !pColumn->GetWidthOption() )
				{
					// Die Spalte behält ihre Breite bei.
					nFixedCols++;
					sal_uLong nColMax = pColumn->GetMax();
					pColumn->SetAbsColWidth( (sal_uInt16)nColMax );

					sal_uLong nRelColWidth =
						(nColMax * nRelTabWidth) / nAbsTabWidth;
					sal_uLong nChkWidth =
						(nRelColWidth * nAbsTabWidth) / nRelTabWidth;
					if( nChkWidth < nColMax )
						nRelColWidth++;
					else if( nChkWidth > nColMax )
						nRelColWidth--;
					pColumn->SetRelColWidth( (sal_uInt16)nRelColWidth );

					nAbs = nAbs + (sal_uInt16)nColMax;
					nRel = nRel + (sal_uInt16)nRelColWidth;
				}
			}

			// Zu verteilende Anteile des Maximums und der relativen und
			// absoluten Breiten. nFixMax entspricht an dieser Stelle
			// nAbs, so dass man gleich nFixMax hätte nehmen können.
			// Der Code ist so aber verständlicher.
			ASSERT( nFixMax == nAbs, "Zwei Schleifen, zwei Summen?" )
			sal_uLong nDistMax = nMax - nFixMax;
			sal_uInt16 nDistAbsTabWidth = nAbsTabWidth - nAbs;
			sal_uInt16 nDistRelTabWidth = nRelTabWidth - nRel;

			for( i=0; i<nCols; i++ )
			{
				SwHTMLTableLayoutColumn *pColumn = GetColumn( i );
				if( pColumn->IsRelWidthOption() && pColumn->GetWidthOption() > 0 )
				{
					// Die Spalte wird anteilig breiter.
					nFixedCols++;
					if( nFixedCols == nCols )
					{
						pColumn->SetAbsColWidth( nAbsTabWidth-nAbs );
						pColumn->SetRelColWidth( nRelTabWidth-nRel );
					}
					else
					{
						sal_uLong nColMax = pColumn->GetMax();
						pColumn->SetAbsColWidth(
							(sal_uInt16)((nColMax * nDistAbsTabWidth) / nDistMax) );
						pColumn->SetRelColWidth(
							(sal_uInt16)((nColMax * nDistRelTabWidth) / nDistMax) );
					}
					nAbs = nAbs + pColumn->GetAbsColWidth();
					nRel = nRel + pColumn->GetRelColWidth();
				}
			}
			ASSERT( nCols==nFixedCols, "Spalte vergessen!" );
		}
		else
		{
			// nein, dann den zu verteilenden Platz auf alle Spalten
			// gleichmäßig verteilen.
			for( sal_uInt16 i=0; i<nCols; i++ )
			{
				sal_uLong nColMax = GetColumn( i )->GetMax();
				GetColumn( i )->SetAbsColWidth(
					(sal_uInt16)((nColMax * nAbsTabWidth) / nMax) );
				GetColumn( i )->SetRelColWidth(
					(sal_uInt16)((nColMax * nRelTabWidth) / nMax) );
			}
		}
	}
	else
	{
		// den über die Minimalbreite herausgehenden Platz entsprechend
		// den einzelnen Spalten anteilig zuschlagen
		if( !nAbsTabWidth )
			nAbsTabWidth = nAbsAvail;
		if( nAbsTabWidth < nMin )
			nAbsTabWidth = (sal_uInt16)nMin;

		if( nAbsTabWidth > nAbsAvail )
		{
			ASSERT( IsTopTable(),
					"Tabelle in Tabelle soll breiter werden als Platz da ist" );
			nAbsAvail = nAbsTabWidth;
		}

		sal_uLong nAbsTabWidthL = nAbsTabWidth;
		nRelTabWidth =
			( nRelAvail ? (sal_uInt16)((nAbsTabWidthL * nRelAvail) / nAbsAvail)
						: nAbsTabWidth );
		double nW = nAbsTabWidth - nMin;
		double nD = (nMax==nMin ? 1 : nMax-nMin);
		sal_uInt16 nAbs = 0, nRel = 0;
		for( sal_uInt16 i=0; i<nCols-1; i++ )
		{
			double nd = GetColumn( i )->GetMax() - GetColumn( i )->GetMin();
			sal_uLong nAbsColWidth = GetColumn( i )->GetMin() + (sal_uLong)((nd*nW)/nD);
			sal_uLong nRelColWidth = nRelAvail
									? (nAbsColWidth * nRelTabWidth) / nAbsTabWidth
									: nAbsColWidth;

			GetColumn( i )->SetAbsColWidth( (sal_uInt16)nAbsColWidth );
			GetColumn( i )->SetRelColWidth( (sal_uInt16)nRelColWidth );
			nAbs = nAbs + (sal_uInt16)nAbsColWidth;
			nRel = nRel + (sal_uInt16)nRelColWidth;
		}
		GetColumn( nCols-1 )->SetAbsColWidth( nAbsTabWidth - nAbs );
		GetColumn( nCols-1 )->SetRelColWidth( nRelTabWidth - nRel );

	}

	// Schritt 4: Für Tabellen in Tabellen kann es links und/oder rechts
	// noch Ausgleichzellen geben. Deren Breite wird jetzt berechnet.
	nInhAbsLeftSpace = 0;
	nInhAbsRightSpace = 0;
	if( !IsTopTable() && (nRelLeftFill>0 || nRelRightFill>0 ||
						  nAbsTabWidth<nAbsAvail) )
	{
		// Die Breite von zusätzlichen Zellen zur Ausrichtung der
		// inneren Tabelle bestimmen
		sal_uInt16 nAbsDist = (sal_uInt16)(nAbsAvail-nAbsTabWidth);
		sal_uInt16 nRelDist = (sal_uInt16)(nRelAvail-nRelTabWidth);
		sal_uInt16 nParentInhAbsLeftSpace = 0, nParentInhAbsRightSpace = 0;

		// Größe und Position der zusätzlichen Zellen bestimmen
		switch( eTableAdjust )
		{
		case SVX_ADJUST_RIGHT:
			nAbsLeftFill = nAbsLeftFill + nAbsDist;
			nRelLeftFill = nRelLeftFill + nRelDist;
			nParentInhAbsLeftSpace = nParentInhAbsSpace;
			break;
		case SVX_ADJUST_CENTER:
			{
				sal_uInt16 nAbsLeftDist = nAbsDist / 2;
				nAbsLeftFill = nAbsLeftFill + nAbsLeftDist;
				nAbsRightFill += nAbsDist - nAbsLeftDist;
				sal_uInt16 nRelLeftDist = nRelDist / 2;
				nRelLeftFill = nRelLeftFill + nRelLeftDist;
				nRelRightFill += nRelDist - nRelLeftDist;
				nParentInhAbsLeftSpace = nParentInhAbsSpace / 2;
				nParentInhAbsRightSpace = nParentInhAbsSpace -
										  nParentInhAbsLeftSpace;
			}
			break;
		case SVX_ADJUST_LEFT:
		default:
			nAbsRightFill = nAbsRightFill + nAbsDist;
			nRelRightFill = nRelRightFill + nRelDist;
			nParentInhAbsRightSpace = nParentInhAbsSpace;
			break;
		}

		ASSERT( !pLeftFillerBox || nRelLeftFill>0,
				"Fuer linke Filler-Box ist keine Breite da!" );
		ASSERT( !pRightFillerBox || nRelRightFill>0,
				"Fuer rechte Filler-Box ist keine Breite da!" );

		// Filler-Breiten werden auf die äußeren Spalten geschlagen, wenn
		// es nach dem ersten Durchlauf keine Boxen für sie gibt (nWidth>0)
		// oder ihre Breite zu klein würde oder wenn es COL-Tags gibt und
		// die Filler-Breite der Umrandung-Breite entspricht (dann haben wir
		// die Tabelle wahrscheinlich selbst exportiert)
		if( nRelLeftFill && !pLeftFillerBox &&
			( nWidthSet>0 || nAbsLeftFill<MINLAY+nInhLeftBorderWidth ||
			  (HasColTags() && nAbsLeftFill < nAbsLeftSpace+nParentInhAbsLeftSpace+20) ) )
//			(nAbsLeftFill<MINLAY || nAbsLeftFill<=nAbsLeftSpace) )
		{
			SwHTMLTableLayoutColumn *pColumn = GetColumn( 0 );
			pColumn->SetAbsColWidth( pColumn->GetAbsColWidth()+nAbsLeftFill );
			pColumn->SetRelColWidth( pColumn->GetRelColWidth()+nRelLeftFill );
			nRelLeftFill = 0;
			nInhAbsLeftSpace = nAbsLeftSpace + nParentInhAbsLeftSpace;
		}
		if( nRelRightFill && !pRightFillerBox &&
			( nWidthSet>0 || nAbsRightFill<MINLAY+nInhRightBorderWidth ||
			  (HasColTags() && nAbsRightFill < nAbsRightSpace+nParentInhAbsRightSpace+20) ) )
//			(nAbsRightFill<MINLAY || nAbsRightFill<=nAbsRightSpace) )
		{
			SwHTMLTableLayoutColumn *pColumn = GetColumn( nCols-1 );
			pColumn->SetAbsColWidth( pColumn->GetAbsColWidth()+nAbsRightFill );
			pColumn->SetRelColWidth( pColumn->GetRelColWidth()+nRelRightFill );
			nRelRightFill = 0;
			nInhAbsRightSpace = nAbsRightSpace + nParentInhAbsRightSpace;
		}
	}
}

static sal_Bool lcl_ResizeLine( const SwTableLine*& rpLine, void* pPara );



void SwHTMLTableLayout::SetWidths( sal_Bool bCallPass2, sal_uInt16 nAbsAvail,
								   sal_uInt16 nRelAvail, sal_uInt16 nAbsLeftSpace,
								   sal_uInt16 nAbsRightSpace,
								   sal_uInt16 nParentInhAbsSpace )
{
	// SetWidth muss am Ende einmal mehr für jede Zelle durchlaufen
	// worden sein.
	nWidthSet++;

	// Schritt 0: Wenn nötig, wird hier noch der Pass2 des Layout-Algorithmus
	// aufgerufen.
	if( bCallPass2 )
		AutoLayoutPass2( nAbsAvail, nRelAvail, nAbsLeftSpace, nAbsRightSpace,
						 nParentInhAbsSpace );

	// Schritt 1: Setzten der neuen Breite an allen Content-Boxen.
	// Da die Boxen nichts von der HTML-Tabellen-Struktur wissen, wird
	// über die HTML-Tabellen-Struktur iteriert. Für Tabellen in Tabellen
	// in Tabellen wird rekursiv SetWidth aufgerufen.
	for( sal_uInt16 i=0; i<nRows; i++ )
	{
		for( sal_uInt16 j=0; j<nCols; j++ )
		{
			SwHTMLTableLayoutCell *pCell = GetCell( i, j );

			SwHTMLTableLayoutCnts* pCntnts = pCell->GetContents();
			while( pCntnts && !pCntnts->IsWidthSet(nWidthSet) )
			{
				SwTableBox *pBox = pCntnts->GetTableBox();
				if( pBox )
				{
					SetBoxWidth( pBox, j, pCell->GetColSpan() );
				}
				else
				{
					sal_uInt16 nAbs = 0, nRel = 0, nLSpace = 0, nRSpace = 0,
						   nInhSpace = 0;
					if( bCallPass2 )
					{
						sal_uInt16 nColSpan = pCell->GetColSpan();
						GetAvail( j, nColSpan, nAbs, nRel );
						nLSpace = GetLeftCellSpace( j, nColSpan );
						nRSpace = GetRightCellSpace( j, nColSpan );
						nInhSpace = GetInhCellSpace( j, nColSpan );
					}
					pCntnts->GetTable()->SetWidths( bCallPass2, nAbs, nRel,
													nLSpace, nRSpace,
													nInhSpace );
				}

				pCntnts->SetWidthSet( nWidthSet );
				pCntnts = pCntnts->GetNext();
			}
		}
	}

	// Schritt 2: Wenn eine Top-Tabelle vorliegt, werden jetzt die Formate
	// der Nicht-Content-Boxen angepasst. Da diese aufgrund der
	// Garbage-Collection in der HTML-Tabelle nicht bekannt sind, müssen
	// wir hier über die Tabelle iterieren. Bei der Gelegenheit wird auch
	// das Tabellen-Frameformat angepasst. Für Tabellen in Tabellen werden
	// stattdessen die Breiten der Filler-Zellen gesetzt.
	if( IsTopTable() )
	{
		sal_uInt16 nCalcTabWidth = 0;
		((SwTable *)pSwTable)->GetTabLines().ForEach( &lcl_ResizeLine,
													  &nCalcTabWidth );
		ASSERT( Abs( nRelTabWidth-nCalcTabWidth ) < COLFUZZY,
				"Tabellenbreite stimmt nicht mit Zeilenbreite überein." );

		// Beim Anpassen des Tabellen-Formats dieses locken, weil sonst
		// die Boxformate erneut angepasst werden. Außerdem muss eine
		// evtl. vorhandene %-Angabe in jedem Fall erhalten bleiben.
		SwFrmFmt *pFrmFmt = pSwTable->GetFrmFmt();
		((SwTable *)pSwTable)->LockModify();
		SwFmtFrmSize aFrmSize( pFrmFmt->GetFrmSize() );
		aFrmSize.SetWidth( nRelTabWidth );
		sal_Bool bRel = bUseRelWidth &&
					text::HoriOrientation::FULL!=pFrmFmt->GetHoriOrient().GetHoriOrient();
		aFrmSize.SetWidthPercent( (sal_uInt8)(bRel ? nWidthOption : 0) );
		pFrmFmt->SetFmtAttr( aFrmSize );
		((SwTable *)pSwTable)->UnlockModify();

		// Wenn die Tabelle in einem Rahmen steht, muss auch noch dessen
		// Breite angepasst werden.
		if( MayBeInFlyFrame() )
		{
			SwFrmFmt *pFlyFrmFmt = FindFlyFrmFmt();
		}

#ifdef DBG_UTIL
		{
			// steht im tblrwcl.cxx
			extern void _CheckBoxWidth( const SwTableLine&, SwTwips );
		if( pLeftFillerBox )
		{
			pLeftFillerBox->GetFrmFmt()->SetFmtAttr(
				SwFmtFrmSize( ATT_VAR_SIZE, nRelLeftFill, 0 ));
		}
		if( pRightFillerBox )
		{
			pRightFillerBox->GetFrmFmt()->SetFmtAttr(
				SwFmtFrmSize( ATT_VAR_SIZE, nRelRightFill, 0 ));
		}
	}
}

void SwHTMLTableLayout::_Resize( sal_uInt16 nAbsAvail, sal_Bool bRecalc )
{
	// Wenn bRecalc gesetzt ist, hat sich am Inhalt der Tabelle etwas
	// geändert. Es muss dann der erste Pass noch einmal durchgeführt
	// werden.
	if( bRecalc )
		AutoLayoutPass1();

	SwRootFrm *pRoot = (SwRootFrm*)GetDoc()->GetCurrentViewShell()->GetLayout();
	if ( pRoot && pRoot->IsCallbackActionEnabled() )
		pRoot->StartAllAction();	//swmod 071108//swmod 071225

	// Sonst können die Breiten gesetzt werden, wobei zuvor aber jeweils
	// noch der Pass 2 laufen muss.
	SetWidths( sal_True, nAbsAvail );

	if ( pRoot && pRoot->IsCallbackActionEnabled() )
		pRoot->EndAllAction( sal_True );	//True per VirDev (Browsen ruhiger)	//swmod 071108//swmod 071225
}



sal_Bool SwHTMLTableLayout::Resize( sal_uInt16 nAbsAvail, sal_Bool bRecalc,
								sal_Bool bForce, sal_uLong nDelay )
{
	if( 0 == nAbsAvail )
		return sal_False;
	ASSERT( IsTopTable(), "Resize darf nur an Top-Tabellen aufgerufen werden" );

	// Darf die Tabelle überhaupt Resized werden oder soll sie es trotzdem?
	if( bMustNotResize && !bForce )
		return sal_False;

	// Darf ein Recalc der Tabelle durchgefuehrt werden?
	if( bMustNotRecalc && !bForce )
		bRecalc = sal_False;

	const SwDoc *pDoc = GetDoc();

	// Wenn es ein Layout gibt, wurde evtl. die Größe der Root-Frames
	// und nicht die der VisArea übergeben. Wenn wir nicht in einem Rahmen
	// stehen, muss die Tabelle allerdings für die VisArea berechnet werden,
	// weil sonst die Umschaltung von relativ nach absolut nicht funktioniert.
	if( pDoc->GetCurrentViewShell() && pDoc->GetCurrentViewShell()->GetViewOptions()->getBrowseMode() )
	{
		const sal_uInt16 nVisAreaWidth = GetBrowseWidthByVisArea( *pDoc );
		if( nVisAreaWidth < nAbsAvail && !FindFlyFrmFmt() )
			nAbsAvail = nVisAreaWidth;
	}

	if( nDelay==0 && aResizeTimer.IsActive() )
	{
		// Wenn beim Aufruf eines synchronen Resize noch ein asynchrones
		// Resize aussteht, dann werden nur die neuen Werte übernommen.

		bRecalc |= bDelayedResizeRecalc;
		nDelayedResizeAbsAvail = nAbsAvail;
		return sal_False;
	}

	// Optimierung:
	// Wenn die Minima/Maxima nicht neu berechnet werden sollen und
	// - die Breite der Tabelle nie neu berechnet werden muss, oder
	// - die Tabelle schon für die übergebene Breite berechnet wurde, oder
	// - der verfügbare Platz kleiner oder gleich der Minimalbreite ist
	//   und die Tabelle bereits die Minimalbreite besitzt, oder
	// - der verfügbare Platz größer ist als die Maximalbreite und
	//   die Tabelle bereits die Maximalbreite besitzt
	//   wird sich an der Tabelle nichts ändern.
	if( !bRecalc && ( !bMustResize ||
					  (nLastResizeAbsAvail==nAbsAvail) ||
					  (nAbsAvail<=nMin && nRelTabWidth==nMin) ||
					  (!bPrcWidthOption && nAbsAvail>=nMax && nRelTabWidth==nMax) ) )
		return sal_False;

	if( nDelay==HTMLTABLE_RESIZE_NOW )
	{
		if( aResizeTimer.IsActive() )
			aResizeTimer.Stop();
		_Resize( nAbsAvail, bRecalc );
	}
	else if( nDelay > 0 )
	{
		nDelayedResizeAbsAvail = nAbsAvail;
		bDelayedResizeRecalc = bRecalc;
		aResizeTimer.SetTimeout( nDelay );
		aResizeTimer.Start();
#ifdef TEST_DELAYED_RESIZE
		Sound::Beep( SOUND_DEFAULT );
#endif
	}
	else
	{
		_Resize( nAbsAvail, bRecalc );
	}

	return sal_True;
}

void SwHTMLTableLayout::BordersChanged( sal_uInt16 nAbsAvail, sal_Bool bRecalc )
{
	bBordersChanged = sal_True;

	Resize( nAbsAvail, bRecalc );
}

/* vim: set noet sw=4 ts=4: */
